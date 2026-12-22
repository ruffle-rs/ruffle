//! flash.net.FileReference object

use std::cell::{Cell, RefCell};

use crate::avm1::activation::Activation;
use crate::avm1::error::Error;
use crate::avm1::globals::date::Date;
use crate::avm1::globals::object::define_listeners;
use crate::avm1::property_decl::{DeclContext, PropertyOrder, StaticDeclarations, SystemClass};
use crate::avm1::{Attribute, NativeObject, Object, Value};
use crate::avm1_stub;
use crate::backend::ui::{FileDialogSelection, FileFilter};
use crate::string::AvmString;
use gc_arena::barrier::unlock;
use gc_arena::lock::Lock;
use gc_arena::{Collect, Gc};
use ruffle_macros::istr;
use url::Url;

#[derive(Clone, Copy, Collect)]
#[collect(no_drop)]
pub struct FileReferenceObject<'gc>(Gc<'gc, FileReferenceData<'gc>>);

impl<'gc> FileReferenceObject<'gc> {
    pub fn new(mc: &gc_arena::Mutation<'gc>) -> Self {
        Self(Gc::new(mc, Default::default()))
    }

    pub fn post_data(self) -> Option<AvmString<'gc>> {
        self.0.post_data.get()
    }

    pub fn init_from_file_selection(
        self,
        activation: &mut Activation<'_, 'gc>,
        result: &dyn FileDialogSelection,
    ) {
        let mc = activation.gc();
        let write = Gc::write(mc, self.0);

        self.0.is_initialised.set(true);

        let date_proto = activation.resolve_prototype([istr!("Date")]);
        if let Some(creation_time) = result.creation_time() {
            let date = Date::from_utc(creation_time);
            let native = NativeObject::Date(Gc::new(mc, date.into()));
            let obj = Object::new_with_native(activation.strings(), date_proto, native);
            unlock!(write, FileReferenceData, creation_date).set(Some(obj));
        }

        if let Some(modification_time) = result.modification_time() {
            let date = Date::from_utc(modification_time);
            let native = NativeObject::Date(Gc::new(mc, date.into()));
            let obj = Object::new_with_native(activation.strings(), date_proto, native);
            unlock!(write, FileReferenceData, modification_date).set(Some(obj));
        }

        let file_type = result.file_type().map(|s| AvmString::new_utf8(mc, s));
        unlock!(write, FileReferenceData, file_type).set(file_type);

        let file_name = Some(AvmString::new_utf8(mc, result.file_name()));
        unlock!(write, FileReferenceData, name).set(file_name);

        let creator = result.creator().map(|s| AvmString::new_utf8(mc, s));
        unlock!(write, FileReferenceData, creator).set(creator);

        self.0.size.replace(result.size());
        self.0.data.replace(result.contents().to_vec());
    }
}

#[derive(Clone, Default, Collect)]
#[collect(no_drop)]
pub struct FileReferenceData<'gc> {
    /// Has this object been initialised from a dialog
    is_initialised: Cell<bool>,

    creation_date: Lock<Option<Object<'gc>>>,
    creator: Lock<Option<AvmString<'gc>>>,
    modification_date: Lock<Option<Object<'gc>>>,
    name: Lock<Option<AvmString<'gc>>>,
    post_data: Lock<Option<AvmString<'gc>>>,
    size: Cell<Option<u64>>,
    file_type: Lock<Option<AvmString<'gc>>>,

    /// The contents of the referenced file
    /// We track this here so that it can be referenced in FileReference.upload
    data: RefCell<Vec<u8>>,
}

const PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    "browse" => method(browse; DONT_ENUM);
    "upload" => method(upload; DONT_ENUM);
    "download" => method(download; DONT_ENUM);
    "cancel" => method(cancel; DONT_ENUM);
};

const OBJECT_DECLS: StaticDeclarations = declare_static_properties! {};

const INSTANCE_DECLS: StaticDeclarations = declare_static_properties! {
    "name" => property(name);
    "type" => property(file_type);
    "size" => property(size);
    "modificationDate" => property(modification_date);
    "creationDate" => property(creation_date);
    "creator" => property(creator);
    "postData" => property(post_data, set_post_data);
};

pub fn create_class<'gc>(
    context: &mut DeclContext<'_, 'gc>,
    super_proto: Object<'gc>,
) -> SystemClass<'gc> {
    let class = context.class(constructor, super_proto, PropertyOrder::PrototypeLast);
    context.define_properties_on(class.proto, PROTO_DECLS(context));
    context.define_properties_on(class.constr, OBJECT_DECLS(context));
    class
}

pub fn creation_date<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::FileReference(file_ref) = this.native() {
        let creation_date = file_ref.0.creation_date.get();
        return Ok(creation_date.map_or(Value::Undefined, Into::into));
    }

    Ok(Value::Undefined)
}

pub fn creator<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::FileReference(file_ref) = this.native() {
        let creator = file_ref.0.creator.get();
        return Ok(creator.map_or(Value::Undefined, Into::into));
    }

    Ok(Value::Undefined)
}

pub fn modification_date<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::FileReference(file_ref) = this.native() {
        let modification_date = file_ref.0.modification_date.get();
        return Ok(modification_date.map_or(Value::Undefined, Into::into));
    }

    Ok(Value::Undefined)
}

pub fn name<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::FileReference(file_ref) = this.native() {
        return Ok(file_ref.0.name.get().map_or(Value::Undefined, Into::into));
    }

    Ok(Value::Undefined)
}

pub fn post_data<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::FileReference(file_ref) = this.native() {
        let post_data = file_ref.0.post_data.get();

        return Ok(post_data.map_or(Value::Undefined, Into::into));
    }

    Ok(Value::Undefined)
}

pub fn set_post_data<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let value = args.get(0).unwrap_or(&Value::Undefined);

    if matches!(value, Value::Null) {
        return Ok(Value::Undefined);
    }

    let post_data = value.coerce_to_string(activation)?;

    if post_data.is_empty() {
        return Ok(Value::Undefined);
    }

    if let NativeObject::FileReference(file_ref) = this.native() {
        let write = Gc::write(activation.gc(), file_ref.0);
        unlock!(write, FileReferenceData, post_data).set(Some(post_data));
    }

    Ok(Value::Undefined)
}

pub fn size<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::FileReference(file_ref) = this.native() {
        let size = file_ref.0.size.get();
        return Ok(size.map_or(Value::Undefined, Value::from_u64_lossy));
    }

    Ok(Value::Undefined)
}

pub fn file_type<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::FileReference(file_ref) = this.native() {
        let file_type = file_ref.0.file_type.get();
        return Ok(file_type.map_or(Value::Undefined, Into::into));
    }

    Ok(Value::Undefined)
}

/// Read a filter field. Only honors own properties (not those inherited from
/// the prototype) and invokes virtual getters defined via `Object.addProperty`.
/// Per Flash, exceptions thrown from such a getter are silently swallowed and
/// the field is treated as missing.
fn get_own_filter_field<'gc>(
    activation: &mut Activation<'_, 'gc>,
    object: Object<'gc>,
    name: AvmString<'gc>,
) -> Option<Value<'gc>> {
    if !object.has_own_property(activation, name) {
        return None;
    }

    object.get(name, activation).ok()
}

fn parse_file_filter_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    array: Object<'gc>,
) -> Result<Option<Vec<FileFilter>>, Error<'gc>> {
    let length = array.length(activation)?;

    // Empty array is not allowed
    if length == 0 {
        return Ok(None);
    }

    let mut filters = Vec::with_capacity(length as usize);

    for i in 0..length {
        let Value::Object(element) = array.get_element(activation, i) else {
            // Method will abort if any non-Object elements are in the list
            return Ok(None);
        };

        let (Some(description), Some(extension), mac_type) = (
            get_own_filter_field(activation, element, istr!("description")),
            get_own_filter_field(activation, element, istr!("extension")),
            get_own_filter_field(activation, element, istr!("macType")),
        ) else {
            return Ok(None);
        };

        let description = description.coerce_to_string(activation)?.to_string();
        let extensions = extension.coerce_to_string(activation)?.to_string();
        let mac_type = match mac_type {
            Some(v) => Some(v.coerce_to_string(activation)?.to_string()),
            None => None,
        };

        // Empty strings are not allowed for desc / extension
        if description.is_empty() || extensions.is_empty() {
            return Ok(None);
        }

        filters.push(FileFilter {
            description,
            extensions,
            mac_type,
        });
    }

    Ok(Some(filters))
}

/// Parse the file filter argument used by `FileReference.browse` and
/// `FileReferenceList.browse`.
///
/// Returns `Ok(Some(filters))` on success, or `Ok(None)` if `browse()` should
/// bail out and return `false` without opening a dialog. Exceptions raised
/// during property coercion are propagated.
pub fn parse_file_filters<'gc>(
    activation: &mut Activation<'_, 'gc>,
    value: Option<Value<'gc>>,
) -> Result<Option<Vec<FileFilter>>, Error<'gc>> {
    match value {
        Some(value) => match value.as_object_ignoring_clip() {
            Some(array) => parse_file_filter_array(activation, array),
            None => Ok(None),
        },
        None => Ok(Some(Vec::new())),
    }
}

pub fn browse<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if !matches!(this.native(), NativeObject::FileReference(_)) {
        return Ok(Value::Undefined);
    }

    let Some(file_filters) = parse_file_filters(activation, args.first().copied())? else {
        return Ok(false.into());
    };

    let dialog = activation.context.ui.display_file_open_dialog(file_filters);

    let result = match dialog {
        Some(dialog) => {
            let process = crate::loader::select_file_dialog_avm1(activation.context, this, dialog);

            activation.context.navigator.spawn_future(process);
            true
        }
        None => false,
    };

    Ok(result.into())
}

pub fn cancel<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "FileReference", "cancel");
    Ok(Value::Undefined)
}

pub fn download<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(url) = args.first() {
        let url_string = url.coerce_to_string(activation)?.to_string();

        // Invalid domain should bail out with false
        let Ok(url) = Url::parse(&url_string) else {
            return Ok(false.into());
        };

        let file_name = match args.get(1) {
            Some(file_name) => file_name.coerce_to_string(activation)?.to_string(),
            None => {
                // Try to get the end of the path as a file name, if we can't bail and return false
                match url.path().split('/').next_back() {
                    Some(path_end) => path_end.to_string(),
                    None => return Ok(false.into()),
                }
            }
        };

        let domain = url.domain().unwrap_or("<unknown domain>").to_string();

        // Create and spawn dialog
        let dialog = activation.context.ui.display_file_save_dialog(
            file_name,
            format!("Select location for download from {domain}"),
        );
        let result = match dialog {
            Some(dialog) => {
                let process = crate::loader::download_file_dialog(
                    activation.context,
                    this,
                    dialog,
                    url_string,
                );

                activation.context.navigator.spawn_future(process);
                true
            }
            None => false,
        };

        return Ok(result.into());
    }

    Ok(false.into())
}

pub fn upload<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::FileReference(file_reference) = this.native() {
        // If we haven't `.browse()`ed something yet, we can't upload it
        if !file_reference.0.is_initialised.get() {
            return Ok(false.into());
        }

        if let Some(url) = args.first() {
            let url_string = url.coerce_to_string(activation)?.to_string();

            // Invalid domain should bail out with false
            let Ok(url) = Url::parse(&url_string) else {
                return Ok(false.into());
            };

            // We should only allow uploads to http(s) urls
            match url.scheme() {
                "https" | "http" => {}
                _ => return Ok(false.into()),
            }

            let file_name = match file_reference.0.name.get() {
                Some(name) => name.to_string(),
                None => "file".to_string(),
            };

            let field_name = match args.get(1) {
                Some(Value::Undefined | Value::Null) | None => "Filedata".to_string(),
                Some(v) => v.coerce_to_string(activation)?.to_string(),
            };

            let post_data = file_reference.0.post_data.get().map(|s| s.to_string());

            let process = crate::loader::upload_file(
                activation.context,
                this,
                url_string,
                file_reference.0.data.borrow().clone(),
                file_name,
                field_name,
                post_data,
            );

            activation.context.navigator.spawn_future(process);

            return Ok(true.into());
        }

        return Ok(false.into());
    }

    Ok(Value::Undefined)
}

fn constructor<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    this.set_native(
        activation.gc(),
        NativeObject::FileReference(FileReferenceObject::new(activation.gc())),
    );

    let mut context = DeclContext::from_activation(activation);
    context.define_properties_on(this, INSTANCE_DECLS(&context));

    define_listeners(activation, this, [], Attribute::empty());

    Ok(Value::Undefined)
}
