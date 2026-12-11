//! Shared AMF0 value deserialization.

use std::collections::HashMap;

use super::amf0_array_length;
use crate::avm1::globals::date::DeferredDateConstruction;
use crate::avm1::globals::date::from_amf0_with_native_constructor as date_from_amf0_with_native_constructor;
use crate::avm1::globals::date::from_deferred_amf0 as deferred_date_from_amf0;
use crate::avm1::globals::xml::from_amf0 as xml_from_amf0;
use crate::avm1::object::parse_canonical_array_index;
use crate::avm1::{Activation, ArrayBuilder, Attribute, Object, Value};
use crate::string::{AvmString, from_utf8};
use flash_lso::types::{Element, Reference, Value as AmfValue};

pub(super) const MAX_AMF0_REFERENCES: usize = u16::MAX as usize + 1;

/// Tracks ordinary AMF0 reference values and LocalConnection XML wire slots.
#[derive(Default)]
pub(crate) struct Amf0ReferenceCache<'gc> {
    pub(super) values: Vec<Value<'gc>>,
    /// Date timestamps indexed by wire reference ID, including XML slots.
    date_times: Vec<Option<f64>>,
    local_connection_xml_references: HashMap<u16, LocalConnectionXmlReference<'gc>>,
    wire_reference_count: usize,
    current_argument_index: usize,
}

#[derive(Clone, Copy)]
struct LocalConnectionXmlReference<'gc> {
    argument_index: usize,
    value: Value<'gc>,
    containing_value: Option<Value<'gc>>,
}

impl<'gc> Amf0ReferenceCache<'gc> {
    /// Allocate the next AMF0 wire reference index.
    fn next_wire_reference_index(&mut self) -> Option<u16> {
        if self.wire_reference_count >= MAX_AMF0_REFERENCES {
            return None;
        }

        let index = self.wire_reference_count as u16;
        self.wire_reference_count += 1;
        self.date_times.push(None);
        Some(index)
    }

    pub(crate) fn insert(&mut self, value: Value<'gc>) {
        if self.next_wire_reference_index().is_some() {
            self.values.push(value);
        }
    }

    /// Register a Date with its timestamp so LocalConnection can instantiate
    /// a distinct Date object when a later property references this slot.
    fn insert_date(&mut self, value: Value<'gc>, time: f64) {
        if let Some(index) = self.next_wire_reference_index() {
            self.values.push(value);
            self.date_times[usize::from(index)] = Some(time);
        }
    }

    /// Track the wire slot of LocalConnection XML without adding it to the
    /// ordinary receive cache. XML references use Flash's argument and
    /// containing-object behavior, while ordinary references retain the
    /// compact receive-cache indexing used by Flash.
    fn insert_local_connection_xml(
        &mut self,
        value: Value<'gc>,
        containing_value: Option<Value<'gc>>,
    ) {
        if let Some(index) = self.next_wire_reference_index() {
            self.local_connection_xml_references.insert(
                index,
                LocalConnectionXmlReference {
                    argument_index: self.current_argument_index,
                    value,
                    containing_value,
                },
            );
        }
    }

    pub(crate) fn set_current_argument_index(&mut self, index: usize) {
        self.current_argument_index = index;
    }

    fn get(&self, reference: Reference) -> Option<Value<'gc>> {
        self.values.get(usize::from(reference.index())).copied()
    }

    fn date_time(&self, reference: Reference) -> Option<f64> {
        self.date_times
            .get(usize::from(reference.index()))
            .copied()
            .flatten()
    }

    fn local_connection_xml_reference(
        &self,
        reference: Reference,
    ) -> Option<LocalConnectionXmlReference<'gc>> {
        self.local_connection_xml_references
            .get(&reference.index())
            .copied()
    }
}

/// Selects the Flash-specific behavior used when deserializing an AMF0 value.
#[derive(Clone, Copy)]
pub(crate) enum DeserializationContext {
    /// NetConnection remoting: XML values participate in the reference table.
    NetConnection,
    /// LocalConnection: Date references create distinct instances. XML wire
    /// slots are tracked separately from the ordinary receive cache.
    LocalConnection,
    /// SharedObject LSO: XML values do not participate in the reference table.
    SharedObject,
}

/// Position of a value within the current AMF0 argument.
#[derive(Clone, Copy)]
pub(super) enum DeserializationLocation {
    /// The value is the root AMF0 argument.
    TopLevel,
    /// The value is an element of an AMF0 array.
    ArrayElement,
    /// The value is a named AMF0 object or ECMA-array property.
    ObjectProperty,
}

/// The value's position and its containing object or array.
#[derive(Clone, Copy)]
pub(super) struct DeserializationFrame<'gc> {
    pub location: DeserializationLocation,
    pub containing_value: Option<Value<'gc>>,
}

/// Deserialize an AMF0 value using the transport's reference-table semantics.
pub(crate) fn deserialize_value<'gc>(
    activation: &mut Activation<'_, 'gc>,
    val: &AmfValue,
    reference_cache: &mut Amf0ReferenceCache<'gc>,
    deserialization_context: DeserializationContext,
    deferred_dates: &mut Vec<DeferredDateConstruction<'gc>>,
    date_constructor: Option<Object<'gc>>,
) -> Value<'gc> {
    deserialize_value_inner(
        activation,
        val,
        reference_cache,
        deserialization_context,
        deferred_dates,
        date_constructor,
        DeserializationFrame {
            location: DeserializationLocation::TopLevel,
            containing_value: None,
        },
    )
}

pub(super) fn deserialize_value_inner<'gc>(
    activation: &mut Activation<'_, 'gc>,
    val: &AmfValue,
    reference_cache: &mut Amf0ReferenceCache<'gc>,
    deserialization_context: DeserializationContext,
    deferred_dates: &mut Vec<DeferredDateConstruction<'gc>>,
    date_constructor: Option<Object<'gc>>,
    frame: DeserializationFrame<'gc>,
) -> Value<'gc> {
    match val {
        AmfValue::Null => Value::Null,
        AmfValue::Undefined => Value::Undefined,
        AmfValue::Number(f) => (*f).into(),
        AmfValue::String(s) => Value::String(AvmString::new_utf8(activation.gc(), s)),
        AmfValue::Bool(b) => (*b).into(),
        AmfValue::ECMAArray { data, .. } => {
            let obj = ArrayBuilder::empty_with_len(activation, amf0_array_length(data.length));

            // Register before decoding children so shared and self-references work.
            reference_cache.insert(obj.into());

            let entries = data.elements.iter().map(Amf0ArrayEntry::Property);
            deserialize_array_entries(activation, obj, entries, |activation, value| {
                deserialize_value_inner(
                    activation,
                    value,
                    reference_cache,
                    deserialization_context,
                    deferred_dates,
                    date_constructor,
                    DeserializationFrame {
                        location: DeserializationLocation::ArrayElement,
                        containing_value: Some(obj.into()),
                    },
                )
            })
        }
        AmfValue::StrictArray { values, .. } => {
            let obj = ArrayBuilder::empty_with_len(activation, amf0_array_length(values.len()));

            // Register before decoding children so shared and self-references work.
            reference_cache.insert(obj.into());

            let entries = values
                .iter()
                .enumerate()
                .map(|(index, value)| Amf0ArrayEntry::Dense { index, value });
            deserialize_array_entries(activation, obj, entries, |activation, value| {
                deserialize_value_inner(
                    activation,
                    value,
                    reference_cache,
                    deserialization_context,
                    deferred_dates,
                    date_constructor,
                    DeserializationFrame {
                        location: DeserializationLocation::ArrayElement,
                        containing_value: Some(obj.into()),
                    },
                )
            })
        }
        AmfValue::Object { data, .. } => {
            let obj = Object::new(
                &activation.context.strings,
                Some(activation.prototypes().object),
            );

            let value: Value<'gc> = obj.into();

            // Register before decoding children so typed-object references work.
            reference_cache.insert(value);

            deserialize_object_entries(
                activation,
                obj,
                data.elements.iter(),
                |activation, child| {
                    deserialize_value_inner(
                        activation,
                        child,
                        reference_cache,
                        deserialization_context,
                        deferred_dates,
                        date_constructor,
                        DeserializationFrame {
                            location: DeserializationLocation::ObjectProperty,
                            containing_value: Some(obj.into()),
                        },
                    )
                },
            )
        }
        AmfValue::Date { data, .. } => {
            let value = match deserialization_context {
                DeserializationContext::LocalConnection | DeserializationContext::NetConnection => {
                    deferred_date_from_amf0(activation, data.time, deferred_dates)
                }
                DeserializationContext::SharedObject => {
                    date_from_amf0_with_native_constructor(activation, date_constructor, data.time)
                }
            };

            reference_cache.insert_date(value, data.time);
            value
        }
        AmfValue::XML { value: content, .. } => {
            // Flash creates a native XML document using the current XML prototype,
            // without invoking the script-visible XML constructor.
            let value = xml_from_amf0(activation, content);

            match deserialization_context {
                DeserializationContext::NetConnection => reference_cache.insert(value),
                DeserializationContext::LocalConnection => {
                    reference_cache.insert_local_connection_xml(value, frame.containing_value);
                }
                DeserializationContext::SharedObject => {}
            }
            value
        }
        AmfValue::Reference(reference) => {
            if matches!(
                deserialization_context,
                DeserializationContext::LocalConnection
            ) {
                if let Some(xml_reference) =
                    reference_cache.local_connection_xml_reference(*reference)
                {
                    if xml_reference.argument_index == reference_cache.current_argument_index {
                        return Value::Undefined;
                    }

                    return match frame.location {
                        DeserializationLocation::TopLevel => xml_reference
                            .containing_value
                            .unwrap_or(xml_reference.value),
                        DeserializationLocation::ArrayElement
                        | DeserializationLocation::ObjectProperty => {
                            frame.containing_value.unwrap_or(Value::Undefined)
                        }
                    };
                }

                // Flash creates a distinct Date instance for each reference.
                if let Some(time) = reference_cache.date_time(*reference) {
                    return deferred_date_from_amf0(activation, time, deferred_dates);
                }
            }

            // Invalid references in malformed files resolve to undefined.
            reference_cache.get(*reference).unwrap_or(Value::Undefined)
        }
        _ => Value::Undefined,
    }
}

/// One entry in an AMF0 array, in wire order.
pub(super) enum Amf0ArrayEntry<'a> {
    Dense { index: usize, value: &'a AmfValue },
    Property(&'a Element),
}

/// Where a decoded AMF0 array entry should be stored.
enum Amf0ArrayProperty<'a> {
    Index(i32),
    Named(&'a Element),
}

/// Populate an AVM1 array using the supplied AMF0 value decoder.
pub(super) fn deserialize_array_entries<'gc, 'a>(
    activation: &mut Activation<'_, 'gc>,
    obj: Object<'gc>,
    entries: impl Iterator<Item = Amf0ArrayEntry<'a>>,
    mut deserialize_value: impl FnMut(&mut Activation<'_, 'gc>, &AmfValue) -> Value<'gc>,
) -> Value<'gc> {
    let root: Value<'gc> = obj.into();

    for entry in entries {
        let (value, property) = match entry {
            Amf0ArrayEntry::Dense { index, value } => {
                (value, Amf0ArrayProperty::Index(index as i32))
            }
            Amf0ArrayEntry::Property(entry) => {
                let property = match parse_canonical_array_index(from_utf8(entry.name()).as_ref()) {
                    Some(index) => Amf0ArrayProperty::Index(index),
                    None => Amf0ArrayProperty::Named(entry),
                };
                (entry.value(), property)
            }
        };

        let child = deserialize_value(activation, value);

        // Every supplied entry is explicit, even when its value is undefined.
        // Missing ECMA-array entries are not present in the iterator and remain holes.
        match property {
            Amf0ArrayProperty::Index(index) => {
                obj.set_element(activation, index, child)
                    .expect("Failed to set an AMF0 array element");
            }
            Amf0ArrayProperty::Named(entry) => {
                obj.define_value(
                    activation.gc(),
                    AvmString::new_utf8(activation.gc(), &entry.name),
                    child,
                    Attribute::empty(),
                );
            }
        }
    }

    root
}

/// Populate an AVM1 object using the supplied AMF0 value decoder.
pub(super) fn deserialize_object_entries<'gc, 'a>(
    activation: &mut Activation<'_, 'gc>,
    obj: Object<'gc>,
    entries: impl Iterator<Item = &'a Element>,
    mut deserialize_value: impl FnMut(&mut Activation<'_, 'gc>, &AmfValue) -> Value<'gc>,
) -> Value<'gc> {
    let root: Value<'gc> = obj.into();

    for entry in entries {
        let child = deserialize_value(activation, entry.value());
        let name = AvmString::new_utf8(activation.gc(), &entry.name);
        obj.define_value(activation.gc(), name, child, Attribute::empty());
    }

    root
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::avm1::error::Error;
    use crate::avm1::test_utils::with_avm;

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

            // LocalConnection XML references must also respect the AMF0 limit.
            reference_cache.insert_local_connection_xml(Value::Null, None);
            assert!(reference_cache.local_connection_xml_references.is_empty());

            Ok(())
        });
    }
}
