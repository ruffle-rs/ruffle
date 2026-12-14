use crate::avm1::object::parse_canonical_array_index;
use crate::avm1::{Activation, Error, NativeObject, Object, Value};
use crate::string::AvmString;
use flash_lso::amf0::writer::{Amf0Writer, CacheKey, ObjWriter};
use flash_lso::types::Value as AmfValue;
use ruffle_macros::istr;

/// AMF0 serializes an object as a TypedObject if its constructor has a class
/// name registered through `Object.registerClass`; otherwise it serializes it as
/// an anonymous object. The registered name is written as the AMF0 class name.
/// Flash determines this name by resolving the object's constructor, avoiding
/// prototype-chain modifications and accessor invocation. This mirrors that
/// behavior by locating the constructor and looking up its registered class name.
fn object_class_name<'gc>(
    activation: &mut Activation<'_, 'gc>,
    object: Object<'gc>,
) -> Option<String> {
    let constructor_key = istr!("constructor");
    let magic_constructor_key = istr!("__constructor__");
    // 1. Check for a mutated local 'constructor' property first.
    // 2. Fall back to the hidden '__constructor__' property (which may be inherited).
    // ASSetPropFlags attributes have no effect on typed object resolution.
    // Instead, as done here, we must look up "constructor"/"__constructor__ directly.
    let ctor = if object.has_own_property(activation, constructor_key) {
        if object.has_own_virtual(activation, constructor_key) {
            None
        } else {
            object.get(constructor_key, activation).ok()
        }
    } else {
        object.get_stored_property(activation, magic_constructor_key)
    };

    match ctor {
        Some(Value::Object(ctor_obj)) => activation
            .context
            .avm1
            .get_class_name_by_constructor(activation.swf_version(), ctor_obj)
            .map(|class_name| class_name.to_utf8_lossy().into_owned()),
        _ => None,
    }
}

/// The AMF0 representation of an AVM1 object before backend-specific writing.
enum Amf0ObjectSerializationKind {
    DisplayObject,
    XmlNode,
    Array,
    Xml(String),
    Date(f64),
    Object(Option<String>),
}

/// Classify an AVM1 object once for either AMF-value or object-writer serialization.
fn classify_amf0_object<'gc>(
    activation: &mut Activation<'_, 'gc>,
    object: Object<'gc>,
    serialization_context: SerializationContext,
    deferred_error: &mut Option<Error<'gc>>,
) -> Result<Amf0ObjectSerializationKind, Error<'gc>> {
    let kind = if object.as_display_object().is_some() {
        Amf0ObjectSerializationKind::DisplayObject
    } else if object.is_native_array() {
        Amf0ObjectSerializationKind::Array
    } else if matches!(object.native(), NativeObject::XmlNode(_))
        && matches!(
            serialization_context,
            SerializationContext::LocalConnection | SerializationContext::NetConnection
        )
    {
        Amf0ObjectSerializationKind::XmlNode
    } else if let NativeObject::Xml(xml) = object.native() {
        // Only XML documents use the AMF0 XML type. XMLNode instances have
        // transport-specific AMF0 representations.
        let string = if matches!(
            serialization_context,
            SerializationContext::LocalConnection | SerializationContext::NetConnection
        ) {
            xml.root()
                .into_string_with_deferred_errors(activation, deferred_error)
        } else {
            xml.root().into_string(activation)?
        };
        Amf0ObjectSerializationKind::Xml(string.to_utf8_lossy().into_owned())
    } else if let NativeObject::Date(date) = object.native() {
        Amf0ObjectSerializationKind::Date(date.get().time())
    } else {
        Amf0ObjectSerializationKind::Object(object_class_name(activation, object))
    };

    Ok(kind)
}

/// The classification shared by top-level AMF-value and nested object-writer output.
enum Amf0ValueSerializationKind<'gc> {
    Primitive(AmfValue),
    Object {
        object: Object<'gc>,
        kind: Amf0ObjectSerializationKind,
    },
}

/// Classify an AVM1 value before either serializer chooses its output backend.
fn classify_amf0_value<'gc>(
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
    serialization_context: SerializationContext,
    deferred_error: &mut Option<Error<'gc>>,
) -> Result<Amf0ValueSerializationKind<'gc>, Error<'gc>> {
    let kind = match value {
        Value::Undefined => Amf0ValueSerializationKind::Primitive(AmfValue::Undefined),
        Value::Null => Amf0ValueSerializationKind::Primitive(AmfValue::Null),
        Value::Bool(bool) => Amf0ValueSerializationKind::Primitive(AmfValue::Bool(bool)),
        Value::Number(number) => Amf0ValueSerializationKind::Primitive(AmfValue::Number(number)),
        Value::String(string) => {
            Amf0ValueSerializationKind::Primitive(AmfValue::String(string.to_string()))
        }
        Value::MovieClip(_) => Amf0ValueSerializationKind::Primitive(AmfValue::Undefined),
        Value::Object(object) => Amf0ValueSerializationKind::Object {
            object,
            kind: classify_amf0_object(activation, object, serialization_context, deferred_error)?,
        },
    };

    Ok(kind)
}

/// Serialize one value, retaining XML attribute conversion errors so the
/// caller can queue the completed message or request before propagating them.
pub(crate) fn serialize_with_context_and_deferred_errors<'gc>(
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
    serialization_context: SerializationContext,
    deferred_error: &mut Option<Error<'gc>>,
) -> Result<AmfValue, Error<'gc>> {
    let mut writer = Amf0Writer::default();
    let classification =
        classify_amf0_value(activation, value, serialization_context, deferred_error)?;
    serialize_classified_value_to_writer(
        activation,
        "root",
        classification,
        &mut writer,
        serialization_context,
        deferred_error,
    )?;

    let value = writer
        .commit_lso("root")
        .into_iter()
        .next()
        .expect("Top-level AMF0 serialization must produce one value")
        .value;
    Ok(value)
}

/// Serialize all LocalConnection arguments with one AMF0 reference table.
/// Flash writes the arguments last-to-first and shares references between them.
pub(crate) fn serialize_arguments_with_shared_references<'gc>(
    activation: &mut Activation<'_, 'gc>,
    values: &[Value<'gc>],
    serialization_context: SerializationContext,
    deferred_error: &mut Option<Error<'gc>>,
) -> Result<Vec<AmfValue>, Error<'gc>> {
    let mut writer = Amf0Writer::default();
    for (index, value) in values.iter().enumerate().rev() {
        let classification =
            classify_amf0_value(activation, *value, serialization_context, deferred_error)?;
        serialize_classified_value_to_writer(
            activation,
            &index.to_string(),
            classification,
            &mut writer,
            serialization_context,
            deferred_error,
        )?;
    }

    let mut values: Vec<AmfValue> = writer
        .commit_lso("root")
        .into_iter()
        .map(|element| element.value)
        .collect();
    values.reverse();
    Ok(values)
}

/// Parse a numeric array key the way Flash's NetConnection AMF serializer does.
/// Leading zeroes are accepted, but leading plus signs, whitespace, and negative
/// values remain associative property names.
fn net_connection_array_index(name: &str) -> Option<u32> {
    // Rust's integer parser accepts a leading '+', but Flash keeps that key associative.
    if name.starts_with('+') {
        None
    } else {
        name.parse::<u32>().ok()
    }
}

/// Build an AMF0 array using the active object writer.
///
/// Top-level and nested arrays serialize their entries into the same writer,
/// so the array and its elements share one AMF0 reference cache.
fn serialize_array_to_writer<'gc>(
    activation: &mut Activation<'_, 'gc>,
    name: &str,
    array: Object<'gc>,
    writer: &mut dyn ObjWriter<'_>,
    serialization_context: SerializationContext,
    deferred_error: &mut Option<Error<'gc>>,
) -> Result<(), Error<'gc>> {
    let (keys, array_info) =
        array_serialization_info_for_array(activation, array, serialization_context);
    let cache_key = CacheKey::from_ptr(array.as_ptr());

    if array_info.is_strict_array {
        let (array_writer, token) = writer.strict_array(cache_key);

        if let Some(mut array_writer) = array_writer {
            for_each_array_entry(
                activation,
                array,
                &keys,
                &array_info,
                |activation, _property_name, value| {
                    serialize_array_element_to_writer(
                        activation,
                        "",
                        value,
                        &mut array_writer,
                        serialization_context,
                        deferred_error,
                    )
                },
            )
            .expect("LocalConnection and NetConnection defer XML stringification errors");
            array_writer.commit(name);
        } else {
            writer.reference(name, token);
        }
    } else {
        // ECMA arrays preserve associative properties and, for LocalConnection,
        // preserve sparse indices without materializing undefined holes.
        let (array_writer, token) = writer.array(cache_key);

        if let Some(mut array_writer) = array_writer {
            for_each_array_entry(
                activation,
                array,
                &keys,
                &array_info,
                |activation, property_name, value| {
                    let property_name =
                        property_name.expect("ECMA array entries have property names");
                    let property_name = property_name.to_utf8_lossy();
                    serialize_value_to_writer(
                        activation,
                        property_name.as_ref(),
                        value,
                        &mut array_writer,
                        serialization_context,
                        deferred_error,
                    )
                },
            )?;
            array_writer.set_length(array_info.length as u32);
            array_writer.commit(name);
        } else {
            writer.reference(name, token);
        }
    }

    Ok(())
}

/// Determine whether a LocalConnection array needs ECMA encoding to preserve
/// entries that would otherwise be indistinguishable from holes in a strict array.
fn array_requires_ecma_encoding<'gc>(
    activation: &mut Activation<'_, 'gc>,
    array: Object<'gc>,
    keys: &[AvmString<'gc>],
) -> bool {
    keys.iter().any(|key| {
        let value = array
            .get_stored_property(activation, *key)
            .unwrap_or(Value::Undefined);
        matches!(value, Value::Undefined | Value::MovieClip(_))
            || matches!(
                value,
                Value::Object(object)
                    if object.as_function().is_some() || object.as_display_object().is_some()
            )
    })
}

/// Retrieve an array index without invoking getters.
fn array_element_for_serialization<'gc>(
    activation: &mut Activation<'_, 'gc>,
    array: Object<'gc>,
    index: usize,
) -> Value<'gc> {
    let name = AvmString::new_utf8(activation.gc(), index.to_string());
    array
        .get_stored_property(activation, name)
        .unwrap_or(Value::Undefined)
}

/// The transport whose AMF0 serialization rules are being applied.
///
/// The context determines both array representation and XML reference handling.
#[derive(Clone, Copy)]
pub(crate) enum SerializationContext {
    /// SharedObject LSO serialization.
    SharedObject,
    /// LocalConnection message serialization.
    LocalConnection,
    /// NetConnection remoting serialization.
    NetConnection,
}

/// The wire representation and effective length selected for an AVM1 array.
struct ArraySerializationInfo {
    is_strict_array: bool,
    length: usize,
}

/// Determine the array representation and entries using one shared set of AVM1 rules.
fn array_serialization_info_for_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    array: Object<'gc>,
    serialization_context: SerializationContext,
) -> (Vec<AvmString<'gc>>, ArraySerializationInfo) {
    let length = array.length(activation).unwrap_or(0).max(0) as usize;
    let keys = array.get_keys(activation, false);
    let requires_ecma_encoding =
        matches!(serialization_context, SerializationContext::LocalConnection)
            && array_requires_ecma_encoding(activation, array, &keys);
    let array_info =
        array_serialization_info(&keys, length, serialization_context, requires_ecma_encoding);

    (keys, array_info)
}

/// Select an array representation using the rules of its transport.
///
/// Keep this shared by both AMF-value and LSO-writer serialization so nested
/// and top-level arrays apply exactly the same classification and length rules.
fn array_serialization_info(
    keys: &[AvmString],
    mut length: usize,
    serialization_context: SerializationContext,
    force_ecma_array: bool,
) -> ArraySerializationInfo {
    let is_strict_array = match serialization_context {
        SerializationContext::SharedObject => {
            // SharedObject arrays are always encoded as ECMA arrays.
            false
        }
        SerializationContext::LocalConnection => {
            for key in keys {
                if let Some(index) = parse_canonical_array_index(key.as_wstr()) {
                    length = length.max(index as usize + 1);
                }
            }

            // LocalConnection preserves holes and noncanonical numeric-looking
            // property names, so only genuinely dense arrays use strict encoding.
            !force_ecma_array
                && keys.len() == length
                && keys.iter().all(|key| {
                    parse_canonical_array_index(key.as_wstr())
                        .is_some_and(|index| (index as usize) < length)
                })
        }
        SerializationContext::NetConnection => {
            // Custom properties force ECMA encoding; numeric keys can extend strict length.
            let mut has_custom_properties = false;
            let mut strict_array_length = length;
            for key in keys {
                if let Some(index) = net_connection_array_index(key.to_utf8_lossy().as_ref()) {
                    if let Some(end) = index.checked_add(1) {
                        strict_array_length = strict_array_length.max(end as usize);
                    }
                } else {
                    has_custom_properties = true;
                }
            }

            if !has_custom_properties {
                length = strict_array_length;
            }

            // NetConnection treats sparse arrays with only numeric keys as
            // strict arrays, serializing holes as explicit undefined values.
            !has_custom_properties
        }
    };

    ArraySerializationInfo {
        is_strict_array,
        length,
    }
}

/// Visit array entries in their serialized order. Strict arrays include every
/// index up to their encoded length; ECMA arrays include only present,
/// non-function properties.
fn for_each_array_entry<'gc>(
    activation: &mut Activation<'_, 'gc>,
    array: Object<'gc>,
    keys: &[AvmString<'gc>],
    array_info: &ArraySerializationInfo,
    mut serialize_entry: impl FnMut(
        &mut Activation<'_, 'gc>,
        Option<AvmString<'gc>>,
        Value<'gc>,
    ) -> Result<(), Error<'gc>>,
) -> Result<(), Error<'gc>> {
    if array_info.is_strict_array {
        for index in 0..array_info.length {
            let value = array_element_for_serialization(activation, array, index);
            serialize_entry(activation, None, value)?;
        }
    } else {
        for key in keys.iter().rev() {
            let value = array
                .get_stored_property(activation, *key)
                .unwrap_or(Value::Undefined);

            if matches!(value, Value::Object(object) if object.as_function().is_some()) {
                continue;
            }

            serialize_entry(activation, Some(*key), value)?;
        }
    }

    Ok(())
}

/// Serialize an array element while preserving its index if it is a function.
fn serialize_array_element_to_writer<'gc>(
    activation: &mut Activation<'_, 'gc>,
    name: &str,
    elem: Value<'gc>,
    writer: &mut dyn ObjWriter<'_>,
    serialization_context: SerializationContext,
    deferred_error: &mut Option<Error<'gc>>,
) -> Result<(), Error<'gc>> {
    if matches!(elem, Value::Object(object) if object.as_function().is_some()) {
        writer.undefined(name);
        Ok(())
    } else {
        serialize_value_to_writer(
            activation,
            name,
            elem,
            writer,
            serialization_context,
            deferred_error,
        )
    }
}

/// Helper to serialize a specific value into the ObjWriter cache architecture.
fn serialize_value_to_writer<'gc>(
    activation: &mut Activation<'_, 'gc>,
    name: &str,
    elem: Value<'gc>,
    writer: &mut dyn ObjWriter<'_>,
    serialization_context: SerializationContext,
    deferred_error: &mut Option<Error<'gc>>,
) -> Result<(), Error<'gc>> {
    if let Value::Object(object) = elem
        && object.as_function().is_some()
    {
        // Flash entirely skips functions during object serialization.
        return Ok(());
    }

    let classification =
        classify_amf0_value(activation, elem, serialization_context, deferred_error)?;
    serialize_classified_value_to_writer(
        activation,
        name,
        classification,
        writer,
        serialization_context,
        deferred_error,
    )
}

fn serialize_classified_value_to_writer<'gc>(
    activation: &mut Activation<'_, 'gc>,
    name: &str,
    classification: Amf0ValueSerializationKind<'gc>,
    writer: &mut dyn ObjWriter<'_>,
    serialization_context: SerializationContext,
    deferred_error: &mut Option<Error<'gc>>,
) -> Result<(), Error<'gc>> {
    match classification {
        Amf0ValueSerializationKind::Primitive(value) => writer.add_element(name, value),
        Amf0ValueSerializationKind::Object { object, kind } => match kind {
            Amf0ObjectSerializationKind::DisplayObject => writer.undefined(name),
            Amf0ObjectSerializationKind::XmlNode => match serialization_context {
                SerializationContext::LocalConnection => writer.undefined(name),
                SerializationContext::NetConnection => {
                    writer.add_element(name, AmfValue::Unsupported)
                }
                SerializationContext::SharedObject => {
                    unreachable!("XMLNode is classified only for LocalConnection and NetConnection")
                }
            },
            Amf0ObjectSerializationKind::Array => {
                serialize_array_to_writer(
                    activation,
                    name,
                    object,
                    writer,
                    serialization_context,
                    deferred_error,
                )?;
            }
            Amf0ObjectSerializationKind::Xml(value) => {
                if matches!(serialization_context, SerializationContext::SharedObject) {
                    // SharedObject LSO values do not occupy XML reference-table entries.
                    writer.add_element(
                        name,
                        AmfValue::XML {
                            value,
                            is_string: true,
                        },
                    );
                } else {
                    // LocalConnection and NetConnection XML values occupy reference-table entries.
                    writer.xml(CacheKey::from_ptr(object.as_ptr()), name, &value, true);
                }
            }
            Amf0ObjectSerializationKind::Date(time) => {
                writer.date(CacheKey::from_ptr(object.as_ptr()), name, time, None)
            }
            Amf0ObjectSerializationKind::Object(class_name) => {
                let key = CacheKey::from_ptr(object.as_ptr());

                if let Some(class_name) = class_name {
                    let (ow, token) = writer.typed_object(&class_name, key);
                    if let Some(mut ow) = ow {
                        recursive_serialize_with_deferred_errors(
                            activation,
                            object,
                            &mut ow,
                            serialization_context,
                            deferred_error,
                        )?;
                        ow.commit(name);
                    } else {
                        writer.reference(name, token);
                    }
                } else {
                    let (ow, token) = writer.object(key);
                    if let Some(mut ow) = ow {
                        recursive_serialize_with_deferred_errors(
                            activation,
                            object,
                            &mut ow,
                            serialization_context,
                            deferred_error,
                        )?;
                        ow.commit(name);
                    } else {
                        writer.reference(name, token);
                    }
                }
            }
        },
    }

    Ok(())
}

/// Serialize the enumerable properties of an object using the given AMF0 context.
pub(crate) fn recursive_serialize<'gc>(
    activation: &mut Activation<'_, 'gc>,
    obj: Object<'gc>,
    writer: &mut dyn ObjWriter<'_>,
    serialization_context: SerializationContext,
) -> Result<(), Error<'gc>> {
    let mut deferred_error = None;
    recursive_serialize_with_deferred_errors(
        activation,
        obj,
        writer,
        serialization_context,
        &mut deferred_error,
    )?;
    if let Some(error) = deferred_error {
        return Err(error);
    }
    Ok(())
}

fn recursive_serialize_with_deferred_errors<'gc>(
    activation: &mut Activation<'_, 'gc>,
    obj: Object<'gc>,
    writer: &mut dyn ObjWriter<'_>,
    serialization_context: SerializationContext,
    deferred_error: &mut Option<Error<'gc>>,
) -> Result<(), Error<'gc>> {
    // Reversed to match flash player ordering
    // Note that because get_keys can recurse, this may result in an OS stack overflow
    // This is still better than Flash's behavior, which results in a memory leak/crash
    for element_name in obj.get_keys(activation, false).into_iter().rev() {
        // Read stored properties directly so inherited data properties are not
        // lost to the ordinary AVM1 prototype lookup depth. This also avoids
        // invoking getters, which AMF serialization represents as `undefined`.
        let elem = obj
            .get_stored_property(activation, element_name)
            .unwrap_or(Value::Undefined);

        let name = element_name.to_utf8_lossy();
        serialize_value_to_writer(
            activation,
            name.as_ref(),
            elem,
            writer,
            serialization_context,
            deferred_error,
        )?;
    }

    Ok(())
}
