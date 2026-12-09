//! LocalConnection-specific AMF0 deserialization behavior.

use super::amf0_array_length;
use super::deserialization::{
    Amf0ArrayEntry, Amf0ReferenceCache, DeserializationContext, deserialize_array_entries,
    deserialize_value,
};
use crate::avm1::globals::date::DeferredDateConstruction;
use crate::avm1::{Activation, ArrayBuilder, Value};
use flash_lso::types::Value as AmfValue;

/// Deserialize one top-level LocalConnection argument using a single AMF0
/// reference cache. References from later sibling properties must resolve to
/// the same objects created while decoding earlier siblings.
pub(crate) fn deserialize_local_connection_value<'gc>(
    activation: &mut Activation<'_, 'gc>,
    val: &AmfValue,
    deserialization_context: DeserializationContext,
    deferred_dates: &mut Vec<DeferredDateConstruction<'gc>>,
) -> Value<'gc> {
    let mut reference_cache = Amf0ReferenceCache::default();

    match val {
        AmfValue::ECMAArray { data, .. } => {
            let array = ArrayBuilder::empty_with_len(activation, amf0_array_length(data.length));
            let root: Value<'gc> = array.into();
            reference_cache.insert(root);

            // The parser can represent leading ECMA-array entries separately
            // from associative properties. They share the argument's reference
            // table and must be visited in wire order.
            let dense_entries = data
                .dense
                .iter()
                .enumerate()
                .map(|(index, value)| Amf0ArrayEntry::Dense { index, value });
            let property_entries = data.elements.iter().map(Amf0ArrayEntry::Property);

            deserialize_array_entries(
                activation,
                array,
                dense_entries.chain(property_entries),
                |activation, value| {
                    deserialize_value(
                        activation,
                        value,
                        &mut reference_cache,
                        deserialization_context,
                        deferred_dates,
                        None,
                    )
                },
            )
        }
        _ => deserialize_value(
            activation,
            val,
            &mut reference_cache,
            deserialization_context,
            deferred_dates,
            None,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{DeserializationContext, deserialize_local_connection_value};
    use crate::avm1::Value;
    use crate::avm1::error::Error;
    use crate::avm1::test_utils::with_avm;
    use crate::string::AvmString;
    use flash_lso::types::{
        ECMAArrayObjectValue, Element, ObjectId, ObjectValue, Value as AmfValue,
    };

    #[test]
    fn local_connection_deserializes_dense_ecma_array_values() {
        with_avm(8, |activation, _this| -> Result<(), Error> {
            let value = AmfValue::ECMAArray {
                id: ObjectId::INVALID,
                data: ECMAArrayObjectValue {
                    dense: vec![
                        AmfValue::Object {
                            id: ObjectId::INVALID,
                            data: ObjectValue {
                                elements: vec![Element::new(
                                    "marker",
                                    AmfValue::String("dense".to_string()),
                                )],
                                class_definition: None,
                            },
                        },
                        AmfValue::Number(42.0),
                    ],
                    elements: Vec::new(),
                    length: 2,
                },
            };

            let mut deferred_dates = Vec::new();
            let array = deserialize_local_connection_value(
                activation,
                &value,
                DeserializationContext::LocalConnection,
                &mut deferred_dates,
            )
            .as_object_ignoring_clip()
            .expect("LocalConnection ECMA array should deserialize to an array");

            let Value::Object(first) = array.get_element(activation, 0) else {
                panic!("First dense ECMA array value should be an object");
            };
            assert_eq!(
                first.get(AvmString::new_utf8(activation.gc(), "marker"), activation)?,
                Value::String(AvmString::new_utf8(activation.gc(), "dense")),
            );
            assert_eq!(array.get_element(activation, 1), 42.0.into());

            Ok(())
        });
    }
}
