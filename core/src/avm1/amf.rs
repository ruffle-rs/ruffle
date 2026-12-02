mod deserialization;
mod local_connection;
mod serialization;

const MAX_AMF0_REFERENCES: usize = u16::MAX as usize + 1;

pub(crate) use deserialization::{Amf0ReferenceCache, DeserializationContext, deserialize_value};
pub(crate) use local_connection::deserialize_local_connection_value;
pub(crate) use serialization::{SerializationContext, recursive_serialize, serialize_with_context};

#[cfg(test)]
mod tests {
    use super::local_connection::LocalConnectionReferenceState;
    use super::serialization::{
        Amf0ValueSerializationKind, array_serialization_info, classify_amf0_value,
    };
    use super::{
        Amf0ReferenceCache, DeserializationContext, MAX_AMF0_REFERENCES, SerializationContext,
        deserialize_local_connection_value, serialize_with_context,
    };
    use crate::avm1::error::Error;
    use crate::avm1::test_utils::with_avm;
    use crate::avm1::{ArrayBuilder, Value};
    use crate::string::AvmString;
    use flash_lso::types::{
        DateValue, ECMAArrayObjectValue, Element, ObjectId, ObjectValue, Value as AmfValue,
    };

    #[test]
    fn top_level_primitive_values_use_amf0_writer() {
        with_avm(8, |activation, _this| -> Result<(), Error> {
            assert_eq!(
                serialize_with_context(
                    activation,
                    Value::Undefined,
                    SerializationContext::NetConnection,
                ),
                AmfValue::Undefined
            );
            assert_eq!(
                serialize_with_context(
                    activation,
                    Value::Null,
                    SerializationContext::NetConnection,
                ),
                AmfValue::Null
            );
            assert_eq!(
                serialize_with_context(
                    activation,
                    Value::Bool(true),
                    SerializationContext::NetConnection,
                ),
                AmfValue::Bool(true)
            );
            assert_eq!(
                serialize_with_context(
                    activation,
                    Value::Number(42.5),
                    SerializationContext::NetConnection,
                ),
                AmfValue::Number(42.5)
            );
            assert_eq!(
                serialize_with_context(
                    activation,
                    Value::String(AvmString::new_utf8(activation.gc(), "value")),
                    SerializationContext::NetConnection,
                ),
                AmfValue::String("value".to_string())
            );

            Ok(())
        });
    }

    #[test]
    fn top_level_arrays_use_amf0_writer() {
        with_avm(8, |activation, _this| -> Result<(), Error> {
            let array = ArrayBuilder::empty_with_len(activation, 2);
            array
                .set_element(activation, 0, Value::Number(1.0))
                .unwrap();
            array
                .set_element(activation, 1, Value::Number(2.0))
                .unwrap();
            let value: Value<'_> = array.into();

            assert!(matches!(
                serialize_with_context(
                    activation,
                    value,
                    SerializationContext::NetConnection,
                ),
                AmfValue::StrictArray { values, .. }
                    if values == vec![AmfValue::Number(1.0), AmfValue::Number(2.0)]
            ));

            assert!(matches!(
                serialize_with_context(
                    activation,
                    value,
                    SerializationContext::SharedObject,
                ),
                AmfValue::ECMAArray { data, .. }
                    if data.dense.is_empty()
                        && data.length == 2
                        && data.elements.len() == 2
            ));

            Ok(())
        });
    }

    #[test]
    fn classify_primitive_values() {
        with_avm(8, |activation, _this| -> Result<(), Error> {
            assert!(matches!(
                classify_amf0_value(activation, Value::Undefined),
                Amf0ValueSerializationKind::Primitive(AmfValue::Undefined)
            ));
            assert!(matches!(
                classify_amf0_value(activation, Value::Null),
                Amf0ValueSerializationKind::Primitive(AmfValue::Null)
            ));
            assert!(matches!(
                classify_amf0_value(activation, Value::Bool(true)),
                Amf0ValueSerializationKind::Primitive(AmfValue::Bool(true))
            ));
            assert!(matches!(
                classify_amf0_value(activation, Value::Number(42.5)),
                Amf0ValueSerializationKind::Primitive(AmfValue::Number(42.5))
            ));
            assert!(matches!(
                classify_amf0_value(
                    activation,
                    Value::String(AvmString::new_utf8(activation.gc(), "value")),
                ),
                Amf0ValueSerializationKind::Primitive(AmfValue::String(value))
                    if value == "value"
            ));

            Ok(())
        });
    }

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
    fn local_connection_reference_state_keeps_sibling_indices_as_placeholders() {
        let root = Value::Null;
        let mut state = LocalConnectionReferenceState::new();

        assert_eq!(state.cache_for_property(root).values, vec![root]);

        let previous_property = AmfValue::Date {
            id: ObjectId::INVALID,
            data: DateValue {
                time: 0.0,
                timezone_or_utc: None,
            },
        };
        state.advance(&previous_property);

        let next_property_cache = state.cache_for_property(root);
        assert_eq!(next_property_cache.values, vec![root, Value::Undefined]);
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
    fn local_connection_deserializes_strict_array_values() {
        with_avm(8, |activation, _this| -> Result<(), Error> {
            let value = AmfValue::StrictArray {
                id: ObjectId::INVALID,
                values: vec![AmfValue::Number(42.0)],
            };

            let mut deferred_dates = Vec::new();
            let array = deserialize_local_connection_value(
                activation,
                &value,
                DeserializationContext::LocalConnection,
                &mut deferred_dates,
            )
            .as_object(activation)
            .expect("LocalConnection strict array should deserialize to an array");

            assert_eq!(array.get_element(activation, 0), 42.0.into());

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
            .as_object(activation)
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
