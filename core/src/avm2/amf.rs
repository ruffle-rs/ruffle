use std::collections::BTreeMap;

use crate::avm2::ArrayStorage;
use crate::avm2::bytearray::ByteArrayStorage;
use crate::avm2::class::Class;
use crate::avm2::index::ArrayIndex;
use crate::avm2::object::{
    ArrayObject, ByteArrayObject, ClassObject, ScriptObject, TObject, VectorObject,
};
use crate::avm2::property::Property;
use crate::avm2::vector::VectorStorage;
use crate::avm2::{Activation, Error, Object, Value};
use crate::string::AvmString;
use enumset::EnumSet;
use flash_lso::types::{
    AMFVersion, DateValue, DictionaryEntry, DictionaryObjectValue, ECMAArrayObjectValue, Element,
    Lso, ObjectId, ObjectValue, VectorObjectValue, VectorPrimitiveValue,
};
use flash_lso::types::{Attribute, ClassDefinition, Value as AmfValue};
use fnv::FnvHashMap;

pub type ObjectTable<'gc> = FnvHashMap<Object<'gc>, ObjectId>;

fn get_or_create_object_id<'gc>(
    object: Object<'gc>,
    object_table: &mut ObjectTable<'gc>,
    amf_version: AMFVersion,
) -> Result<ObjectId, AmfValue> {
    if amf_version != AMFVersion::AMF3 {
        return Ok(ObjectId::INVALID);
    }

    if let Some(id) = object_table.get(&object) {
        return Err(AmfValue::Amf3ObjectReference(*id));
    }

    let id = ObjectId(object_table.len() as i64);
    object_table.insert(object, id);
    Ok(id)
}

/// Serializes a single value the way `writeObject` writes it: only the value,
/// without the header and padding of the LSO format that flash_lso writes
/// around it.
pub fn serialize_value_bytes<'gc>(
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
    amf_version: AMFVersion,
) -> Option<Vec<u8>> {
    let amf = serialize_value(activation, value, amf_version, &mut Default::default());
    let element = Element::new("", amf);
    let mut lso = flash_lso::types::Lso::new(vec![element], "", amf_version);
    let bytes = flash_lso::write::write_to_bytes(&mut lso).ok()?;
    // This is kind of hacky: We need to strip out the header and any padding so that we only write
    // the value. In the future, there should be a method to do this in the flash_lso crate.
    let element_padding = match amf_version {
        AMFVersion::AMF0 => 8,
        AMFVersion::AMF3 => 7,
    };
    Some(
        bytes[flash_lso::write::header_length(&lso.header) + element_padding..bytes.len() - 1]
            .to_vec(),
    )
}

/// Serialize a Value to an AmfValue
pub fn serialize_value<'gc>(
    activation: &mut Activation<'_, 'gc>,
    elem: Value<'gc>,
    amf_version: AMFVersion,
    object_table: &mut ObjectTable<'gc>,
) -> AmfValue {
    match elem.normalize() {
        Value::Undefined => AmfValue::Undefined,
        Value::Null => AmfValue::Null,
        Value::Bool(b) => AmfValue::Bool(b),
        Value::Number(f) => AmfValue::Number(f),
        // Integers are unsupported in AMF0, and must be converted to Number regardless of whether
        // it can be represented as an integer.
        Value::Integer(i) if amf_version == AMFVersion::AMF0 => AmfValue::Number(i as f64),
        Value::Integer(i) => AmfValue::Integer(i),
        Value::String(s) => AmfValue::String(s.to_string()),
        Value::Object(o) => {
            if o.as_function_object().is_some() {
                // NOTE: `FunctionObject`-valued keys are skipped during
                // serialization of objects in `recursive_serialize`. However,
                // if AS3 attempts to directly serialize a `Function` with e.g.
                // `byteArray.writeObject(new Function())`, this path will be
                // hit and an `undefined` will be written.
                AmfValue::Undefined
            } else if o.as_display_object().is_some() {
                AmfValue::Undefined
            } else if let Some(array_storage) = o.as_array_storage() {
                let id = match get_or_create_object_id(o, object_table, amf_version) {
                    Ok(id) => id,
                    Err(reference) => return reference,
                };
                let len = array_storage.length() as u32;
                drop(array_storage);

                let mut values = Vec::new();
                // Don't serialize properties from the vtable (we don't want a 'length' field)
                recursive_serialize(activation, o, &mut values, None, amf_version, object_table)
                    .unwrap();

                if amf_version == AMFVersion::AMF3 {
                    let mut dense = vec![];
                    let mut sparse = vec![];
                    // ActionScript `Array`s can have non-number properties, and these properties
                    // are confirmed and tested to also be serialized, so do not limit the values
                    // iterated over by the length of the internal array data.
                    for (i, elem) in values.into_iter().enumerate() {
                        if elem.name == i.to_string() {
                            dense.push(elem.value);
                        } else {
                            sparse.push(elem);
                        }
                    }

                    AmfValue::ECMAArray {
                        id,
                        data: ECMAArrayObjectValue {
                            dense,
                            elements: sparse,
                            length: len,
                        },
                    }
                } else {
                    // TODO: is this right?
                    AmfValue::ECMAArray {
                        id,
                        data: ECMAArrayObjectValue {
                            dense: vec![],
                            elements: values,
                            length: len,
                        },
                    }
                }
            } else if let Some(vec) = o.as_vector_storage() {
                let val_type = vec.value_type();
                if val_type == Some(activation.avm2().class_defs().int) {
                    let int_vec: Vec<_> = vec.iter().map(|v| v.as_i32()).collect();
                    AmfValue::VectorInt(VectorPrimitiveValue {
                        values: int_vec,
                        fixed_length: vec.is_fixed(),
                    })
                } else if val_type == Some(activation.avm2().class_defs().uint) {
                    let uint_vec: Vec<_> = vec.iter().map(|v| v.as_u32()).collect();
                    AmfValue::VectorUInt(VectorPrimitiveValue {
                        values: uint_vec,
                        fixed_length: vec.is_fixed(),
                    })
                } else if val_type == Some(activation.avm2().class_defs().number) {
                    let num_vec: Vec<_> = vec.iter().map(|v| v.as_f64()).collect();
                    AmfValue::VectorDouble(VectorPrimitiveValue {
                        values: num_vec,
                        fixed_length: vec.is_fixed(),
                    })
                } else {
                    let id = match get_or_create_object_id(o, object_table, amf_version) {
                        Ok(id) => id,
                        Err(reference) => return reference,
                    };
                    let obj_vec: Vec<_> = vec
                        .iter()
                        .map(|v| serialize_value(activation, v, amf_version, object_table))
                        .collect();

                    let val_type = val_type.unwrap_or(activation.avm2().class_defs().object);

                    let name = class_to_alias(activation, val_type);
                    AmfValue::VectorObject {
                        id,
                        data: VectorObjectValue {
                            values: obj_vec,
                            object_type_name: name,
                            fixed_length: vec.is_fixed(),
                        },
                    }
                }
            } else if let Some(date) = o.as_date_object() {
                let time = date
                    .date_time()
                    .map(|date_time| date_time.timestamp_millis() as f64);

                // "Invalid Date" is serialized as a NaN
                let time = time.unwrap_or(f64::NAN);

                let id = match get_or_create_object_id(o, object_table, amf_version) {
                    Ok(id) => id,
                    Err(reference) => return reference,
                };
                AmfValue::Date {
                    id,
                    data: DateValue {
                        time,
                        timezone_or_utc: None,
                    },
                }
            } else if let Some(xml) = o.as_xml_object() {
                // `is_string` is `true` for the AS3 XML class
                AmfValue::XML {
                    value: xml.node().xml_to_xml_string(activation).to_string(),
                    is_string: true,
                }
            } else if let Some(bytearray) = o.as_bytearray() {
                AmfValue::ByteArray(bytearray.bytes().to_vec())
            } else if let Some(dictionary) = o.as_dictionary_object() {
                // FIXME change this once weak keys are implemented
                let has_weak_keys = false;

                let id = match get_or_create_object_id(o, object_table, amf_version) {
                    Ok(id) => id,
                    Err(reference) => return reference,
                };
                let mut dictionary_body = Vec::new();

                let mut last_index = dictionary.get_next_enumerant(0, activation).unwrap();
                while last_index != 0 {
                    let name = dictionary
                        .get_enumerant_name(last_index, activation)
                        .unwrap();
                    let value = dictionary
                        .get_enumerant_value(last_index, activation)
                        .unwrap();

                    // Serialize both name and value
                    let name = get_or_create_value(activation, name, object_table, amf_version);
                    let value = get_or_create_value(activation, value, object_table, amf_version);

                    dictionary_body.push(DictionaryEntry { key: name, value });

                    last_index = dictionary
                        .get_next_enumerant(last_index, activation)
                        .unwrap();
                }

                AmfValue::Dictionary {
                    id,
                    data: DictionaryObjectValue {
                        elements: dictionary_body,
                        weak_keys: has_weak_keys,
                    },
                }
            } else {
                let id = match get_or_create_object_id(o, object_table, amf_version) {
                    Ok(id) => id,
                    Err(reference) => return reference,
                };
                let class = o.instance_class();
                let name = class_to_alias(activation, class);

                let mut attributes = EnumSet::empty();
                if serializes_dynamic_properties(activation, class) {
                    attributes.insert(Attribute::Dynamic);
                }

                let mut object_body = Vec::new();
                let mut static_properties = Vec::new();
                recursive_serialize(
                    activation,
                    o,
                    &mut object_body,
                    Some(&mut static_properties),
                    amf_version,
                    object_table,
                )
                .unwrap();
                AmfValue::Object {
                    id,
                    data: ObjectValue {
                        elements: object_body,
                        class_definition: if amf_version == AMFVersion::AMF3 {
                            Some(ClassDefinition {
                                name,
                                attributes,
                                static_properties,
                            })
                        } else {
                            None
                        },
                    },
                }
            }
        }
    }
}

fn alias_to_class<'gc>(
    activation: &mut Activation<'_, 'gc>,
    alias: AvmString<'gc>,
) -> Result<ClassObject<'gc>, Error<'gc>> {
    if let Some(class_object) = activation.avm2().get_class_by_alias(alias) {
        Ok(class_object)
    } else {
        Ok(activation.avm2().classes().object)
    }
}

fn class_to_alias<'gc>(activation: &mut Activation<'_, 'gc>, class: Class<'gc>) -> String {
    if let Some(alias) = activation.avm2().get_alias_by_class(class) {
        alias.to_string()
    } else {
        "".to_string()
    }
}

/// Whether Flash serializes the dynamic properties of instances of `class`.
/// `XMLList` is dynamic, but its children aren't stored as dynamic properties.
/// See https://github.com/adobe/avmplus/blob/858d034a3bd3a54d9b70909386435cf4aec81d21/core/AvmSerializer.cpp#L294-L297
fn serializes_dynamic_properties<'gc>(
    activation: &mut Activation<'_, 'gc>,
    class: Class<'gc>,
) -> bool {
    !class.is_sealed() && class != activation.avm2().class_defs().xml_list
}

/// Serialize an Object and any children to a AMF object
pub fn recursive_serialize<'gc>(
    activation: &mut Activation<'_, 'gc>,
    obj: Object<'gc>,
    elements: &mut Vec<Element>,
    static_properties: Option<&mut Vec<String>>,
    amf_version: AMFVersion,
    object_table: &mut ObjectTable<'gc>,
) -> Result<(), Error<'gc>> {
    if let Some(static_properties) = static_properties {
        let vtable = obj.vtable();
        // TODO: respect versioning
        // Flash appears to use vtable iteration order, but we sort ours
        // to make our test output consistent.
        let mut props = vtable.public_properties().collect::<Vec<_>>();
        props.sort_by_key(|(name, _)| *name);

        for (name, prop) in props {
            if let Property::Method { .. } = prop {
                continue;
            }
            if let Property::Virtual { get, set } = prop
                && !(get.is_some() && set.is_some())
            {
                continue;
            }

            let value = Value::from(obj).get_public_property(name, activation)?;
            let name = name.to_utf8_lossy().to_string();
            let elem =
                get_or_create_element(activation, name.clone(), value, object_table, amf_version);

            elements.push(elem);
            static_properties.push(name);
        }
    }

    // Flash avoids enumerating properties of non-dynamic classes.
    // This can be observed by attempting to serialize a sealed Proxy subclass.
    if !serializes_dynamic_properties(activation, obj.instance_class()) {
        return Ok(());
    }

    let mut last_index = obj.get_next_enumerant(0, activation)?;
    while last_index != 0 {
        let name = obj
            .get_enumerant_name(last_index, activation)?
            .coerce_to_string(activation)?;
        let value = obj.get_enumerant_value(last_index, activation)?;

        // If the value is a `Function`, skip the entry.
        if value
            .as_object()
            .and_then(|o| o.as_function_object())
            .is_none()
        {
            let name = name.to_utf8_lossy().to_string();
            let elem = get_or_create_element(activation, name, value, object_table, amf_version);
            elements.push(elem);
        }

        last_index = obj.get_next_enumerant(last_index, activation)?;
    }
    Ok(())
}

fn get_or_create_element<'gc>(
    activation: &mut Activation<'_, 'gc>,
    name: String,
    val: Value<'gc>,
    object_table: &mut ObjectTable<'gc>,
    amf_version: AMFVersion,
) -> Element {
    let value = get_or_create_value(activation, val, object_table, amf_version);

    Element::new(name, value)
}

fn get_or_create_value<'gc>(
    activation: &mut Activation<'_, 'gc>,
    val: Value<'gc>,
    object_table: &mut ObjectTable<'gc>,
    amf_version: AMFVersion,
) -> AmfValue {
    serialize_value(activation, val, amf_version, object_table)
}

/// Deserialize a AmfValue to a Value
pub fn deserialize_value<'gc>(
    activation: &mut Activation<'_, 'gc>,
    val: &AmfValue,
) -> Result<Value<'gc>, Error<'gc>> {
    let mut x = BTreeMap::new();
    deserialize_value_impl(activation, val, &mut x)
}

pub fn deserialize_value_impl<'gc>(
    activation: &mut Activation<'_, 'gc>,
    val: &AmfValue,
    object_map: &mut BTreeMap<ObjectId, Object<'gc>>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(match val {
        AmfValue::Null => Value::Null,
        AmfValue::Undefined => Value::Undefined,
        AmfValue::Number(f) => (*f).into(),
        AmfValue::Integer(num) => (*num).into(),
        AmfValue::String(s) => Value::String(AvmString::new_utf8(activation.gc(), s)),
        AmfValue::Bool(b) => (*b).into(),
        AmfValue::ByteArray(bytes) => {
            let storage = ByteArrayStorage::from_vec(activation.context, bytes.clone());
            let bytearray = ByteArrayObject::from_storage(activation.context, storage);
            bytearray.into()
        }
        AmfValue::ECMAArray { id, data } => {
            let empty_storage = ArrayStorage::new(0);
            let array = ArrayObject::from_storage(activation.context, empty_storage);
            object_map.insert(*id, array.into());

            // First let's create an array out of `values` (dense portion), then we add the elements onto it.
            let mut arr: Vec<Option<Value<'gc>>> = Vec::with_capacity(data.dense.len());
            for value in &data.dense {
                arr.push(Some(deserialize_value_impl(activation, value, object_map)?));
            }
            array
                .storage_mut(activation.gc())
                .replace_dense_storage(arr);

            // Now let's add each element as a property
            for element in &data.elements {
                let name = ruffle_wstr::from_utf8(element.name());
                let value = deserialize_value_impl(activation, element.value(), object_map)?;

                // If the name of the element was a valid array index, we set an
                // element on the array instead of setting a dynamic property.
                if let Some(index) = ArrayIndex::from_wstr(&name) {
                    array.set_element(activation.gc(), index, value);
                } else {
                    array.set_dynamic_property(
                        AvmString::new(activation.gc(), name),
                        value,
                        activation.gc(),
                    );
                }
            }
            array.into()
        }
        AmfValue::StrictArray { id, values } => {
            let empty_storage = ArrayStorage::new(0);
            let array = ArrayObject::from_storage(activation.context, empty_storage);
            object_map.insert(*id, array.into());

            let mut arr: Vec<Option<Value<'gc>>> = Vec::with_capacity(values.len());
            for value in values {
                arr.push(Some(deserialize_value_impl(activation, value, object_map)?));
            }

            array
                .storage_mut(activation.gc())
                .replace_dense_storage(arr);

            array.into()
        }
        AmfValue::Object { id, data } => {
            let target_class = if let Some(class) = &data.class_definition {
                let name = AvmString::new_utf8(activation.gc(), &class.name);
                alias_to_class(activation, name)?
            } else {
                activation.avm2().classes().object
            };
            let obj = target_class.construct(activation, &[])?;
            object_map.insert(*id, obj.as_object().unwrap());

            for entry in &data.elements {
                let name = entry.name();
                let value = deserialize_value_impl(activation, entry.value(), object_map)?;
                // Flash player logs the error and continues deserializing the rest of the object,
                // even when calling a customer setter
                if let Err(e) = obj.set_public_property(
                    AvmString::new_utf8(activation.gc(), name),
                    value,
                    activation,
                ) {
                    tracing::warn!(
                        "Ignoring error deserializing AMF property for field {name:?}: {e:?}"
                    );

                    if let Some(e) = e.as_avm_error() {
                        let stringified = e.coerce_to_string(activation)?;

                        // Flash player *traces* the error (without a stacktrace)
                        activation.context.avm_trace(&stringified.to_string());
                    }
                }
            }

            obj
        }
        AmfValue::Date { data, .. } => activation
            .avm2()
            .classes()
            .date
            .construct(activation, &[data.time.into()])?,
        AmfValue::XML { value: content, .. } => activation.avm2().classes().xml.construct(
            activation,
            &[Value::String(AvmString::new_utf8(activation.gc(), content))],
        )?,
        AmfValue::VectorDouble(data) => {
            let storage = VectorStorage::from_values(
                data.values.iter().map(|v| (*v).into()).collect(),
                data.fixed_length,
                Some(activation.avm2().class_defs().number),
            );
            VectorObject::from_vector(storage, activation).into()
        }
        AmfValue::VectorUInt(data) => {
            let storage = VectorStorage::from_values(
                data.values.iter().map(|v| (*v).into()).collect(),
                data.fixed_length,
                Some(activation.avm2().class_defs().uint),
            );
            VectorObject::from_vector(storage, activation).into()
        }
        AmfValue::VectorInt(data) => {
            let storage = VectorStorage::from_values(
                data.values.iter().map(|v| (*v).into()).collect(),
                data.fixed_length,
                Some(activation.avm2().class_defs().int),
            );
            VectorObject::from_vector(storage, activation).into()
        }
        AmfValue::VectorObject { id, data } => {
            let name = AvmString::new_utf8(activation.gc(), &data.object_type_name);
            let class = alias_to_class(activation, name)?;

            // Create an empty vector, as it has to exist in the map before reading children, in case they reference it
            let empty_storage =
                VectorStorage::new(0, data.fixed_length, Some(class.inner_class_definition()));
            let obj = VectorObject::from_vector(empty_storage, activation);
            object_map.insert(*id, obj.into());

            let new_values = data
                .values
                .iter()
                .map(|v| {
                    deserialize_value_impl(activation, v, object_map).map(|value| {
                        // There's no Vector.<void>: convert any
                        // Undefined items in the Vector to Null.
                        if matches!(value, Value::Undefined) {
                            Value::Null
                        } else {
                            value
                        }
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;

            // Swap in the actual values
            obj.storage_mut(activation.gc()).replace_storage(new_values);

            obj.into()
        }
        AmfValue::Dictionary { id, data } => {
            let obj = activation
                .avm2()
                .classes()
                .dictionary
                .construct(activation, &[data.weak_keys.into()])?
                .as_object()
                .unwrap();

            object_map.insert(*id, obj);
            let dict_obj = obj
                .as_dictionary_object()
                .expect("Failed to get dictionary from constructed object");

            for entry in &data.elements {
                let key = deserialize_value_impl(activation, &entry.key, object_map)?;
                let value = deserialize_value_impl(activation, &entry.value, object_map)?;

                if let Value::Object(key) = key {
                    dict_obj.set_property_by_object(key, value, activation.gc());
                } else {
                    let key_string = key.coerce_to_string(activation)?;
                    dict_obj.set_dynamic_property(key_string, value, activation.gc());
                }
            }
            dict_obj.into()
        }
        AmfValue::Custom(..) => {
            tracing::error!("Deserialization not yet implemented for Custom: {:?}", val);
            Value::Undefined
        }
        AmfValue::Reference(_) => {
            tracing::error!(
                "Deserialization not yet implemented for Reference: {:?}",
                val
            );
            Value::Undefined
        }
        AmfValue::AMF3(val) => deserialize_value_impl(activation, val, object_map)?,
        AmfValue::Unsupported => Value::Undefined,
        AmfValue::Amf3ObjectReference(r) => {
            if let Some(o) = object_map.get(r) {
                (*o).into()
            } else {
                tracing::error!(
                    "AMF3 deserializer got an object reference {r:?} to an object we've not seen yet"
                );
                Value::Undefined
            }
        }
    })
}

/// Deserializes a Lso into an object containing the properties stored
pub fn deserialize_lso<'gc>(
    activation: &mut Activation<'_, 'gc>,
    lso: &Lso,
) -> Result<Object<'gc>, Error<'gc>> {
    let obj = ScriptObject::new_object(activation.context);

    for child in &lso.body {
        obj.set_dynamic_property(
            AvmString::new_utf8(activation.gc(), &child.name),
            deserialize_value(activation, child.value())?,
            activation.gc(),
        );
    }

    Ok(obj)
}
