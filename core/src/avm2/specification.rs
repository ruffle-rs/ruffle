use crate::avm2::dynamic_map::DynamicKey;
use crate::avm2::function::BoundMethod;
use crate::avm2::method::{Method, ParamConfig};
use crate::avm2::multiname::Multiname;
use crate::avm2::object::TObject as _;
use crate::avm2::traits::{Trait, TraitKind};
use crate::avm2::{Activation, Avm2, ClassObject, QName, Value};
use crate::context::UpdateContext;
use crate::string::AvmString;
use crate::stub::Stub;
use fnv::{FnvHashMap, FnvHashSet};
use serde::Serialize;
use std::borrow::Cow;
use std::fs::File;
use std::path::Path;

// This function is used in macros and they require such signature with &bool.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(b: &bool) -> bool {
    !(*b)
}

fn escape_string(string: AvmString) -> String {
    let mut output = String::new();
    output.push('\"');

    for c in string.chars() {
        let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
        let escape = match u8::try_from(c as u32) {
            Ok(b'"') => "\\\"",
            Ok(b'\\') => "\\\\",
            Ok(b'\n') => "\\n",
            Ok(b'\r') => "\\r",
            Ok(b'\t') => "\\t",
            Ok(0x08) => "\\b",
            Ok(0x0C) => "\\f",
            _ => {
                output.push(c);
                continue;
            }
        };

        output.push_str(escape);
    }

    output.push('\"');
    output
}

fn format_value(value: &Value) -> Option<String> {
    match value.normalize() {
        Value::Undefined => None,
        Value::Null => Some("null".to_string()),
        Value::Bool(value) => Some(value.to_string()),
        Value::Number(value) => Some(value.to_string()),
        Value::Integer(value) => Some(value.to_string()),
        Value::String(value) => Some(escape_string(value)),
        Value::Object(_) => None,
    }
}

fn format_signature(params: &[ParamConfig], is_variadic: bool) -> Vec<ParamInfo> {
    let mut result = Vec::with_capacity(params.len());

    for param in params {
        result.push(ParamInfo {
            type_info: param
                .param_type_name
                .and_then(|m| m.local_name())
                .map(|n| n.to_string())
                .unwrap_or_else(|| "*".to_string()),
            value: param.default_value.and_then(|v| format_value(&v)),
            variadic: false,
        });
    }

    if is_variadic {
        result.push(ParamInfo {
            type_info: "*".to_string(),
            value: None,
            variadic: true,
        })
    }

    result
}

#[derive(Serialize, Default)]
struct ClassInfo {
    #[serde(skip_serializing_if = "is_false")]
    dynamic: bool,

    #[serde(skip_serializing_if = "Option::is_none")]
    extends: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    implements: Option<String>,

    #[serde(skip_serializing_if = "is_false")]
    #[serde(rename = "final")]
    is_final: bool,
}

#[derive(Serialize, Default)]
struct VariableInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "type")]
    type_info: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,

    #[serde(skip_serializing_if = "is_false")]
    stubbed: bool,
}

impl VariableInfo {
    pub fn from_value<'gc>(value: Value<'gc>, activation: &mut Activation<'_, 'gc>) -> Self {
        Self {
            type_info: match value.normalize() {
                Value::Bool(_) => Some("Boolean".to_string()),
                Value::Number(_) => Some("Number".to_string()),
                Value::Integer(_) => Some("int".to_string()),
                Value::String(_) => Some("String".to_string()),
                Value::Object(_) => Some("Object".to_string()),
                _ => Some("*".to_string()),
            },
            value: value
                .coerce_to_string(activation)
                .ok()
                .map(|v| v.to_string()),
            stubbed: false,
        }
    }
}

#[derive(Serialize, Default)]
struct ParamInfo {
    #[serde(rename = "type")]
    type_info: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "default")]
    value: Option<String>,

    #[serde(skip_serializing_if = "is_false")]
    variadic: bool,
}

#[derive(Serialize)]
struct FunctionInfo {
    args: Vec<ParamInfo>,
    returns: String,
    #[serde(skip_serializing_if = "is_false")]
    stubbed: bool,
}

impl FunctionInfo {
    pub fn from_method(method: Method, stubbed: bool) -> Self {
        Self {
            returns: method
                .return_type()
                .and_then(|m| m.local_name())
                .map(|n| n.to_string())
                .unwrap_or_else(|| "void".to_string()),
            args: format_signature(method.signature(), method.is_variadic()),
            stubbed,
        }
    }

    pub fn from_bound_method(executable: &BoundMethod, stubbed: bool) -> Self {
        Self {
            returns: executable
                .return_type()
                .and_then(|m| m.local_name())
                .map(|n| n.to_string())
                .unwrap_or_else(|| "void".to_string()),
            args: format_signature(executable.signature(), executable.is_variadic()),
            stubbed,
        }
    }
}

#[derive(Serialize, Default)]
struct TraitList {
    #[serde(rename = "const")]
    #[serde(skip_serializing_if = "FnvHashMap::is_empty")]
    constants: FnvHashMap<String, VariableInfo>,

    #[serde(rename = "var")]
    #[serde(skip_serializing_if = "FnvHashMap::is_empty")]
    variables: FnvHashMap<String, VariableInfo>,

    #[serde(skip_serializing_if = "FnvHashMap::is_empty")]
    function: FnvHashMap<String, FunctionInfo>,

    #[serde(skip_serializing_if = "FnvHashMap::is_empty")]
    getter: FnvHashMap<String, VariableInfo>,

    #[serde(skip_serializing_if = "FnvHashMap::is_empty")]
    setter: FnvHashMap<String, VariableInfo>,
}

#[derive(Serialize, Default)]
struct Definition {
    #[serde(skip_serializing_if = "Option::is_none")]
    classinfo: Option<ClassInfo>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "static")]
    static_traits: Option<TraitList>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "instance")]
    instance_traits: Option<TraitList>,

    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "prototype")]
    prototype: Option<TraitList>,
}

#[derive(Default)]
struct ClassStubs {
    methods: FnvHashSet<Cow<'static, str>>,
    getters: FnvHashSet<Cow<'static, str>>,
    setters: FnvHashSet<Cow<'static, str>>,
}

impl ClassStubs {
    pub fn for_class(class_name: &str, stubs: &FnvHashSet<&Stub>) -> Self {
        let mut result = ClassStubs::default();

        for stub in stubs
            .iter()
            .filter(|s| s.avm2_class() == Some(Cow::Borrowed(class_name)))
        {
            match stub {
                Stub::Avm2Method { method, .. } => {
                    result.methods.insert(method.clone());
                }
                Stub::Avm2Getter { property, .. } => {
                    result.getters.insert(property.clone());
                }
                Stub::Avm2Setter { property, .. } => {
                    result.setters.insert(property.clone());
                }
                _ => {}
            }
        }

        result
    }

    pub fn has_method(&self, name: &str) -> bool {
        self.methods.contains(name)
    }

    pub fn has_getter(&self, name: &str) -> bool {
        self.getters.contains(name)
    }

    pub fn has_setter(&self, name: &str) -> bool {
        self.setters.contains(name)
    }
}

impl Definition {
    fn from_class<'gc>(
        class_object: ClassObject<'gc>,
        activation: &mut Activation<'_, 'gc>,
        stubs: &ClassStubs,
    ) -> Self {
        let mut definition = Self::default();
        let i_class = class_object.inner_class_definition();
        let c_class = i_class
            .c_class()
            .expect("inner_class_definition should be an i_class");

        if i_class.is_final() {
            definition.classinfo.get_or_insert_default().is_final = true;
        }
        if !i_class.is_sealed() {
            definition.classinfo.get_or_insert_default().dynamic = true;
        }
        if let Some(super_name) = i_class
            .super_class_name()
            .as_ref()
            .and_then(Multiname::local_name)
            && &super_name != b"Object"
        {
            definition.classinfo.get_or_insert_default().extends = Some(super_name.to_string());
        }

        let prototype = class_object.prototype();
        let prototype_base = prototype.base();
        let prototype_values = prototype_base.values();
        for (key, value) in prototype_values.iter() {
            let name = match key {
                DynamicKey::String(name) => *name,
                DynamicKey::Uint(key) => AvmString::new_utf8(activation.gc(), key.to_string()),
                DynamicKey::Object(object) => {
                    Value::Object(*object).coerce_to_string(activation).unwrap()
                }
            };
            if &name != b"constructor" {
                Self::add_prototype_value(name, value.value, &mut definition.prototype, activation);
            }
        }

        // Some builtin classes (e.g. `Error`) construct their prototype as a typed
        // instance of their own class, so that assignments like `prototype.name =
        // "Error"` in the static initializer resolve through the VTable to a slot
        // rather than the dynamic property map walked above. Walk those slots too,
        // so such properties aren't misreported as unimplemented.
        if prototype.instance_class() == i_class {
            for class_trait in i_class.traits() {
                if !class_trait.name().namespace().is_public_unnamed() {
                    continue;
                }
                if let TraitKind::Slot { default_value, .. } = class_trait.kind() {
                    let trait_name = class_trait.name().local_name();
                    if let Ok(current_value) =
                        Value::from(prototype).get_public_property(trait_name, activation)
                        && !current_value.strict_eq(default_value)
                    {
                        Self::add_prototype_value(
                            trait_name,
                            current_value,
                            &mut definition.prototype,
                            activation,
                        );
                    }
                }
            }
        }

        Self::fill_traits(
            activation.avm2(),
            c_class.traits(),
            &mut definition.static_traits,
            stubs,
        );
        Self::fill_traits(
            activation.avm2(),
            i_class.traits(),
            &mut definition.instance_traits,
            stubs,
        );

        definition
    }

    fn add_prototype_value<'gc>(
        name: AvmString<'gc>,
        value: Value<'gc>,
        output: &mut Option<TraitList>,
        activation: &mut Activation<'_, 'gc>,
    ) {
        if let Some(object) = value.as_object() {
            if let Some(function_object) = object.as_function_object() {
                let executable = function_object.executable();

                output.get_or_insert_default().function.insert(
                    name.to_string(),
                    FunctionInfo::from_bound_method(executable, false),
                );
            }
        } else {
            output.get_or_insert_default().variables.insert(
                name.to_string(),
                VariableInfo::from_value(value, activation),
            );
        }
    }

    fn fill_traits<'gc>(
        avm2: &Avm2<'gc>,
        traits: &[Trait<'gc>],
        output: &mut Option<TraitList>,
        stubs: &ClassStubs,
    ) {
        for class_trait in traits {
            if !class_trait.name().namespace().is_public_unnamed()
                && !class_trait
                    .name()
                    .namespace()
                    .exact_version_match(avm2.namespaces.as3)
            {
                continue;
            }
            let trait_name = class_trait.name().local_name().to_string();
            match class_trait.kind() {
                TraitKind::Slot {
                    slot_type,
                    default_value,
                    ..
                } => {
                    output.get_or_insert_default().variables.insert(
                        trait_name,
                        VariableInfo {
                            type_info: slot_type.get_local_name().map(|n| n.to_string()),
                            value: format_value(default_value),
                            stubbed: false,
                        },
                    );
                }
                TraitKind::Const {
                    slot_type,
                    default_value,
                    ..
                } => {
                    output.get_or_insert_default().constants.insert(
                        trait_name,
                        VariableInfo {
                            type_info: slot_type.get_local_name().map(|n| n.to_string()),
                            value: format_value(default_value),
                            stubbed: false,
                        },
                    );
                }
                TraitKind::Method { method, .. } => {
                    let stubbed = stubs.has_method(&trait_name);
                    output
                        .get_or_insert_default()
                        .function
                        .insert(trait_name, FunctionInfo::from_method(*method, stubbed));
                }
                TraitKind::Getter { method, .. } => {
                    let stubbed = stubs.has_getter(&trait_name);
                    output.get_or_insert_default().getter.insert(
                        trait_name,
                        VariableInfo {
                            type_info: Some(
                                method
                                    .return_type()
                                    .and_then(|m| m.local_name())
                                    .map(|n| n.to_string())
                                    .unwrap_or_else(|| "*".to_string()),
                            ),
                            value: None,
                            stubbed,
                        },
                    );
                }
                TraitKind::Setter { method, .. } => {
                    let stubbed = stubs.has_setter(&trait_name);
                    output.get_or_insert_default().setter.insert(
                        trait_name,
                        VariableInfo {
                            type_info: Some(
                                method
                                    .signature()
                                    .first()
                                    .and_then(|p| p.param_type_name)
                                    .and_then(|m| m.local_name())
                                    .map(|t| t.to_string())
                                    .unwrap_or_else(|| "*".to_string()),
                            ),
                            value: None,
                            stubbed,
                        },
                    );
                }
                TraitKind::Class { .. } => {}
            }
        }
    }
}

pub fn capture_specification(context: &mut UpdateContext, output: &Path) {
    let stubs = crate::stub::get_known_stubs();

    let mut definitions = FnvHashMap::<String, Definition>::default();

    let defs = context.avm2.playerglobals_domain.defs().clone();
    let mut activation = Activation::from_nothing(context);
    for (name, namespace, _) in defs.iter() {
        let value = activation
            .context
            .avm2
            .playerglobals_domain
            .get_defined_value(&mut activation, QName::new(namespace, name))
            .expect("Builtins shouldn't error");

        let namespace_uri = namespace.as_uri(activation.strings());
        let namespace_uri = namespace_uri.to_utf8_lossy();
        let name = name.to_utf8_lossy();

        if let Some(object) = value.as_object() {
            if let Some(class) = object.as_class_object() {
                let class_name = class
                    .inner_class_definition()
                    .name()
                    .to_qualified_name_err_message(activation.gc())
                    .to_string();
                let class_stubs = ClassStubs::for_class(&class_name, &stubs);
                definitions.insert(
                    class_name,
                    Definition::from_class(class, &mut activation, &class_stubs),
                );
            } else if let Some(function_object) = object.as_function_object() {
                let executable = function_object.executable();

                let namespace_stubs = ClassStubs::for_class(&namespace_uri, &stubs);
                let definition = definitions.entry(namespace_uri.into()).or_default();
                let instance_traits = definition.instance_traits.get_or_insert_default();
                let fn_info =
                    FunctionInfo::from_bound_method(executable, namespace_stubs.has_method(&name));
                instance_traits.function.insert(name.into(), fn_info);
            }
        } else {
            let definition = definitions.entry(namespace_uri.into()).or_default();
            let instance_traits = definition.instance_traits.get_or_insert_default();
            instance_traits.constants.insert(
                name.into(),
                VariableInfo::from_value(value, &mut activation),
            );
        }
    }
    serde_json::to_writer_pretty(&File::create(output).unwrap(), &definitions).unwrap();
    tracing::info!("Wrote stub report to {output:?}");
}
