mod deserialization;
mod local_connection;
mod serialization;

/// Convert an AMF0 array length to AVM1's signed 32-bit representation.
///
/// Both ECMAArray and StrictArray encode their lengths as unsigned 32-bit
/// values. Flash's signed interpretation is verified for ECMAArray; applying
/// the same bit-preserving conversion to StrictArray follows their shared
/// wire representation.
pub(super) fn amf0_array_length(length: impl TryInto<u32>) -> i32 {
    length.try_into().unwrap_or(u32::MAX) as i32
}

pub(crate) use deserialization::{Amf0ReferenceCache, DeserializationContext, deserialize_value};
pub(crate) use local_connection::deserialize_local_connection_value;
pub(crate) use serialization::{
    SerializationContext, serialize_arguments_with_shared_references,
    serialize_shared_object_properties, serialize_with_context_and_deferred_errors,
};
