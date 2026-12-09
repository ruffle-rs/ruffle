mod deserialization;
mod local_connection;
mod serialization;

const MAX_AMF0_REFERENCES: usize = u16::MAX as usize + 1;

/// Convert an AMF0 array length to AVM1's signed 32-bit representation.
///
/// AMF0 lengths are unsigned, but AVM1 stores array lengths as an `i32`. Clamp
/// oversized values to `i32::MAX` rather than wrapping them to a negative
/// length.
pub(super) fn amf0_array_length(length: impl TryInto<i32>) -> i32 {
    // TODO: Determine how Flash handles ECMAArray lengths above `i32::MAX`.
    length.try_into().unwrap_or(i32::MAX)
}

pub(crate) use deserialization::{Amf0ReferenceCache, DeserializationContext, deserialize_value};
pub(crate) use local_connection::deserialize_local_connection_value;
pub(crate) use serialization::{SerializationContext, recursive_serialize, serialize_with_context};

#[cfg(test)]
mod tests {
    use super::serialization::array_serialization_info;
    use super::{
        Amf0ReferenceCache, DeserializationContext, MAX_AMF0_REFERENCES, SerializationContext,
        deserialize_local_connection_value,
    };
    use crate::avm1::Value;
    use crate::avm1::error::Error;
    use crate::avm1::test_utils::with_avm;
    use crate::string::AvmString;
    use flash_lso::types::{
        ECMAArrayObjectValue, Element, ObjectId, ObjectValue, Value as AmfValue,
    };

    #[test]
    fn reference_cache_stops_at_the_amf0_reference_limit() {
        with_avm(8, |_activation, _this| -> Result<(), Error> {
            let mut reference_cache = Amf0ReferenceCache::default();

            // AMF0 references use a 16-bit index, so indices 0 through 65535
            // are the complete set of representable references.
            for _ in 0..=u16::MAX {
                reference_cache.insert(Value::Undefined);
            }
            assert_eq!(reference_cache.values.len(), MAX_AMF0_REFERENCES);

            // Additional objects cannot be addressed by an AMF0 reference.
            reference_cache.insert(Value::Null);
            assert_eq!(reference_cache.values.len(), MAX_AMF0_REFERENCES);

            Ok(())
        });
    }

    #[test]
    fn array_serialization_info_applies_transport_specific_rules() {
        with_avm(8, |activation, _this| -> Result<(), Error> {
            let dense_keys = vec![AvmString::new_utf8(activation.gc(), "0")];
            let dense = array_serialization_info(
                &dense_keys,
                0,
                SerializationContext::LocalConnection,
                false,
            );
            assert!(dense.is_strict_array);
            assert_eq!(dense.length, 1);

            let dense_with_explicit_undefined = array_serialization_info(
                &dense_keys,
                1,
                SerializationContext::LocalConnection,
                true,
            );
            assert!(!dense_with_explicit_undefined.is_strict_array);
            assert_eq!(dense_with_explicit_undefined.length, 1);

            let sparse_keys = vec![
                AvmString::new_utf8(activation.gc(), "0"),
                AvmString::new_utf8(activation.gc(), "3"),
            ];
            let local_connection = array_serialization_info(
                &sparse_keys,
                4,
                SerializationContext::LocalConnection,
                false,
            );
            assert!(!local_connection.is_strict_array);
            assert_eq!(local_connection.length, 4);

            let net_connection = array_serialization_info(
                &sparse_keys,
                4,
                SerializationContext::NetConnection,
                false,
            );
            assert!(net_connection.is_strict_array);
            assert_eq!(net_connection.length, 4);

            let custom_keys = vec![AvmString::new_utf8(activation.gc(), "+1")];
            let net_connection_custom = array_serialization_info(
                &custom_keys,
                0,
                SerializationContext::NetConnection,
                false,
            );
            assert!(!net_connection_custom.is_strict_array);

            let mixed_keys = vec![
                AvmString::new_utf8(activation.gc(), "2147483648"),
                AvmString::new_utf8(activation.gc(), "4294967296"),
            ];
            let net_connection_mixed = array_serialization_info(
                &mixed_keys,
                1,
                SerializationContext::NetConnection,
                false,
            );
            assert!(!net_connection_mixed.is_strict_array);
            assert_eq!(net_connection_mixed.length, 1);

            let shared_object =
                array_serialization_info(&dense_keys, 1, SerializationContext::SharedObject, false);
            assert!(!shared_object.is_strict_array);

            Ok(())
        });
    }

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
