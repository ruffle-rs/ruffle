mod deserialization;
mod local_connection;
mod serialization;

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
pub(crate) use serialization::{
    SerializationContext, recursive_serialize, serialize_arguments_with_shared_references,
    serialize_with_context_and_deferred_errors,
};
