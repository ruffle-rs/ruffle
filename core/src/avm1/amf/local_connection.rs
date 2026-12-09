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
