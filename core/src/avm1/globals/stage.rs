//! Stage object
//!
//! TODO: This is a very rough stub with not much implementation.

use crate::avm1::activation::Activation;
use crate::avm1::error::Error;
use crate::avm1::globals::array::ArrayBuilder;
use crate::avm1::object::NativeObject;
use crate::avm1::parameters::ParametersExt;
use crate::avm1::property_decl::{DeclContext, PropertyOrder, StaticDeclarations, SystemClass};
use crate::avm1::{Object, Value};
use crate::avm1_stub;
use crate::avm2::bytearray::ByteArrayStorage;
use crate::avm2::object::ByteArrayObject;
use crate::bitmap::bitmap_data::{BitmapData, Color};
use crate::display_object::StageDisplayState;
use crate::string::{AvmString, FromWStr, WStr, WString};
use crate::timer::TimerCallback;
use ruffle_macros::istr;
use ruffle_render::backend::{
    BufferUsage, Context3DBlendFactor, Context3DCompareMode, Context3DMipFilter, Context3DProfile,
    Context3DStencilAction, Context3DTextureFilter, Context3DTextureFormat, Context3DTriangleFace,
    Context3DVertexBufferFormat, Context3DWrapMode, ProgramType,
};
use ruffle_render::bitmap::{PixelRegion, PixelSnapping};
use ruffle_render::commands::{CommandHandler, CommandList};
use ruffle_render::quality::StageQuality;
use ruffle_render::transform::Transform;

const OBJECT_DECLS: StaticDeclarations = declare_static_properties! {
    "align" => property(align, set_align);
    "scaleMode" => property(scale_mode, set_scale_mode);
    "height" => property(height);
    "width" => property(width);
    "showMenu" => property(show_menu, set_show_menu);
    "displayState" => property(display_state, set_display_state);
    "stage3Ds" => property(stage3ds; VERSION_9);
};

const STAGE3D_PROXY_DECLS: StaticDeclarations = declare_static_properties! {
    "context3D" => property(stage3d_context3d);
    "requestContext3D" => method(request_context3d);
    "requestContext3DMatchingProfiles" => method(request_context3d_matching_profiles);
    "addEventListener" => method(stage3d_add_event_listener);
    "removeEventListener" => method(stage3d_remove_event_listener);
    "_dispatchContext3DCreate" => method(dispatch_stage3d_context3d_create; DONT_ENUM);
    "_dispatchContext3DError" => method(dispatch_stage3d_context3d_error; DONT_ENUM);
    "x" => property(stage3d_x, set_stage3d_x);
    "y" => property(stage3d_y, set_stage3d_y);
    "visible" => property(stage3d_visible, set_stage3d_visible);
};

const CONTEXT3D_PROXY_DECLS: StaticDeclarations = declare_static_properties! {
    "profile" => property(context3d_profile);
    "driverInfo" => property(context3d_driver_info);
    "enableErrorChecking" => property(context3d_enable_error_checking, set_context3d_enable_error_checking);
    "backBufferWidth" => property(back_buffer_width);
    "backBufferHeight" => property(back_buffer_height);
    "maxBackBufferWidth" => property(max_back_buffer_width);
    "maxBackBufferHeight" => property(max_back_buffer_height);
    "configureBackBuffer" => method(configure_back_buffer);
    "clear" => method(clear_context3d);
    "present" => method(present_context3d);
    "dispose" => method(dispose_context3d);
    "drawToBitmapData" => method(draw_to_bitmap_data);
    "_processDeferredStage3D" => method(process_deferred_stage3d; DONT_ENUM);
    "createIndexBuffer" => method(create_index_buffer);
    "createVertexBuffer" => method(create_vertex_buffer);
    "createProgram" => method(create_program);
    "createTexture" => method(create_texture);
    "createRectangleTexture" => method(create_rectangle_texture);
    "createCubeTexture" => method(create_cube_texture);
    "createVideoTexture" => method(create_video_texture);
    "setProgram" => method(set_program);
    "setProgramConstantsFromVector" => method(set_program_constants_from_vector);
    "setProgramConstantsFromByteArray" => method(set_program_constants_from_byte_array);
    "setProgramConstantsFromMatrix" => method(set_program_constants_from_matrix);
    "setVertexBufferAt" => method(set_vertex_buffer_at);
    "drawTriangles" => method(draw_triangles);
    "setTextureAt" => method(set_texture_at);
    "setSamplerStateAt" => method(set_sampler_state_at);
    "setRenderToTexture" => method(set_render_to_texture);
    "setRenderToBackBuffer" => method(set_render_to_back_buffer);
    "setScissorRectangle" => method(set_scissor_rectangle);
    "setStencilActions" => method(set_stencil_actions);
    "setStencilReferenceValue" => method(set_stencil_reference_value);
    "setCulling" => method(set_culling);
    "setColorMask" => method(set_color_mask);
    "setDepthTest" => method(set_depth_test);
    "setBlendFactors" => method(set_blend_factors);
};

const CONTEXT3D_OBJECT_DECLS: StaticDeclarations = declare_static_properties! {
    "supportsVideoTexture" => property(context3d_supports_video_texture);
};

const VERTEX_BUFFER_PROXY_DECLS: StaticDeclarations = declare_static_properties! {
    "uploadFromVector" => method(upload_vertex_buffer_from_vector);
    "uploadFromByteArray" => method(upload_vertex_buffer_from_byte_array);
    "dispose" => method(dispose_resource);
};

const INDEX_BUFFER_PROXY_DECLS: StaticDeclarations = declare_static_properties! {
    "uploadFromVector" => method(upload_index_buffer_from_vector);
    "uploadFromByteArray" => method(upload_index_buffer_from_byte_array);
    "dispose" => method(dispose_resource);
};

const PROGRAM3D_PROXY_DECLS: StaticDeclarations = declare_static_properties! {
    "upload" => method(upload_program);
    "dispose" => method(dispose_program);
};

const TEXTURE_PROXY_DECLS: StaticDeclarations = declare_static_properties! {
    "uploadFromBitmapData" => method(upload_texture_from_bitmap_data);
    "uploadFromByteArray" => method(upload_texture_from_byte_array);
    "uploadCompressedTextureFromByteArray" => method(upload_compressed_texture_from_byte_array);
    "addEventListener" => method(texture_add_event_listener);
    "removeEventListener" => method(texture_remove_event_listener);
    "_completeAsyncCompressedTextureUpload" => method(complete_async_compressed_texture_upload; DONT_ENUM);
    "dispose" => method(dispose_resource);
};

const RECTANGLE_TEXTURE_PROXY_DECLS: StaticDeclarations = declare_static_properties! {
    "uploadFromBitmapData" => method(upload_texture_from_bitmap_data);
    "uploadFromByteArray" => method(upload_texture_from_byte_array);
    "dispose" => method(dispose_resource);
};

pub struct Stage3DClasses<'gc> {
    pub stage3d: SystemClass<'gc>,
    pub context3d: SystemClass<'gc>,
    pub index_buffer: SystemClass<'gc>,
    pub vertex_buffer: SystemClass<'gc>,
    pub program: SystemClass<'gc>,
}

fn abstract_constructor<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    Err(throw_error(
        activation,
        "This Stage3D class cannot be constructed directly",
    ))
}

fn create_class_with_declarations<'gc>(
    context: &mut DeclContext<'_, 'gc>,
    super_proto: Object<'gc>,
    declarations: StaticDeclarations,
) -> SystemClass<'gc> {
    let class = context.native_class(
        abstract_constructor,
        None,
        super_proto,
        PropertyOrder::PrototypeFirst,
    );
    context.define_properties_on(class.proto, declarations(context));
    class
}

pub fn create_stage3d_classes<'gc>(
    context: &mut DeclContext<'_, 'gc>,
    super_proto: Object<'gc>,
) -> Stage3DClasses<'gc> {
    let stage3d = create_class_with_declarations(context, super_proto, STAGE3D_PROXY_DECLS);
    let context3d = create_class_with_declarations(context, super_proto, CONTEXT3D_PROXY_DECLS);
    context.define_properties_on(context3d.constr, CONTEXT3D_OBJECT_DECLS(context));
    Stage3DClasses {
        stage3d,
        context3d,
        index_buffer: create_class_with_declarations(
            context,
            super_proto,
            INDEX_BUFFER_PROXY_DECLS,
        ),
        vertex_buffer: create_class_with_declarations(
            context,
            super_proto,
            VERTEX_BUFFER_PROXY_DECLS,
        ),
        program: create_class_with_declarations(context, super_proto, PROGRAM3D_PROXY_DECLS),
    }
}

fn class_prototype<'gc>(
    activation: &mut Activation<'_, 'gc>,
    path: &[&str],
) -> Option<Object<'gc>> {
    let path = path
        .iter()
        .map(|name| AvmString::new_utf8(activation.gc(), *name))
        .collect::<Vec<_>>();
    match activation.resolve_prototype(path) {
        Some(Value::Object(object)) => Some(object),
        _ => None,
    }
}

pub fn create<'gc>(context: &mut DeclContext<'_, 'gc>) -> Object<'gc> {
    let stage = Object::new(context.strings, Some(context.object_proto));
    context.define_properties_on(stage, OBJECT_DECLS(context));
    stage
}

fn stage3d_proxy<'gc>(
    activation: &mut Activation<'_, 'gc>,
    stage3d: crate::avm2::object::Stage3DObject<'gc>,
) -> Object<'gc> {
    if let Some(proxy) = stage3d.avm1_object() {
        return proxy;
    }
    let object_proto = class_prototype(activation, &["flash", "display", "Stage3D"])
        .unwrap_or_else(|| activation.prototypes().object);
    let proxy = Object::new_with_native(
        activation.strings(),
        Some(object_proto),
        NativeObject::Stage3D(stage3d),
    );
    let mut context = DeclContext::from_activation(activation);
    context.define_properties_on(proxy, STAGE3D_PROXY_DECLS(&context));
    stage3d.set_avm1_object(activation.gc(), proxy);
    proxy
}

fn stage3ds<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let stage3ds = activation.context.stage.stage3ds().to_vec();
    let proxies: Vec<Value<'gc>> = stage3ds
        .into_iter()
        .map(|stage3d| stage3d_proxy(activation, stage3d).into())
        .collect();
    Ok(ArrayBuilder::new(activation).with(proxies).into())
}

fn stage3d_context3d<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Stage3D(stage3d) = this.native() else {
        return Ok(Value::Null);
    };
    let Some(context3d) = stage3d.context3d() else {
        return Ok(Value::Null);
    };
    if let Some(proxy) = context3d.avm1_object() {
        return Ok(proxy.into());
    }
    let object_proto = class_prototype(activation, &["flash", "display3D", "Context3D"])
        .unwrap_or_else(|| activation.prototypes().object);
    let proxy = Object::new_with_native(
        activation.strings(),
        Some(object_proto),
        NativeObject::Context3D(context3d),
    );
    let mut decl_context = DeclContext::from_activation(activation);
    decl_context.define_properties_on(proxy, CONTEXT3D_PROXY_DECLS(&decl_context));
    context3d.set_avm1_object(activation.gc(), proxy);
    Ok(proxy.into())
}

fn stage3d_x<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Stage3D(stage3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    Ok(stage3d.x().into())
}

fn set_stage3d_x<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Stage3D(stage3d) = this.native() {
        let x = args.get_value(0).coerce_to_f64(activation)?;
        if x.is_nan() {
            return Ok(Value::Undefined);
        }
        if !(-8192.0..=8191.0).contains(&x) {
            return Err(throw_error(activation, "Invalid Stage3D coordinate"));
        }
        stage3d.set_x(x);
    }
    Ok(Value::Undefined)
}

fn stage3d_y<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Stage3D(stage3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    Ok(stage3d.y().into())
}

fn set_stage3d_y<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Stage3D(stage3d) = this.native() {
        let y = args.get_value(0).coerce_to_f64(activation)?;
        if y.is_nan() {
            return Ok(Value::Undefined);
        }
        if !(-8192.0..=8191.0).contains(&y) {
            return Err(throw_error(activation, "Invalid Stage3D coordinate"));
        }
        stage3d.set_y(y);
    }
    Ok(Value::Undefined)
}

fn stage3d_visible<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Stage3D(stage3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    Ok(stage3d.visible().into())
}

fn set_stage3d_visible<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Stage3D(stage3d) = this.native() {
        let visible = args.get_value(0).as_bool(activation.swf_version());
        stage3d.set_visible(visible);
    }
    Ok(Value::Undefined)
}

const PROFILES_HIGH_TO_LOW: &[(&[u8], Context3DProfile)] = &[
    (b"standardExtended", Context3DProfile::StandardExtended),
    (b"standard", Context3DProfile::Standard),
    (
        b"standardConstrained",
        Context3DProfile::StandardConstrained,
    ),
    (b"baselineExtended", Context3DProfile::BaselineExtended),
    (b"baseline", Context3DProfile::Baseline),
    (
        b"baselineConstrained",
        Context3DProfile::BaselineConstrained,
    ),
];

fn parse_profile<'gc>(
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(usize, Context3DProfile), Error<'gc>> {
    let profile = value.coerce_to_string(activation)?;
    let profile = profile.as_wstr();
    PROFILES_HIGH_TO_LOW
        .iter()
        .enumerate()
        .find(|(_, (name, _))| profile == *name)
        .map(|(rank, (_, parsed))| (rank, *parsed))
        .ok_or_else(|| throw_error(activation, "Invalid Context3D profile"))
}

fn request_context3d<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Stage3D(stage3d) = this.native() else {
        return Ok(Value::Undefined);
    };

    let profile = match args.get(1) {
        None | Some(Value::Undefined) => Context3DProfile::Baseline,
        Some(value) => parse_profile(activation, *value)?.1,
    };
    stage3d.set_requesting_context3d(activation.gc(), profile);
    Ok(Value::Undefined)
}

fn request_context3d_matching_profiles<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Stage3D(stage3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    let profiles = args.get_object(activation, 0)?;
    let length = profiles.length(activation)?.max(0) as usize;
    if length == 0 {
        return Err(throw_error(activation, "Invalid Context3D profiles"));
    }
    let mut best: Option<(usize, Context3DProfile)> = None;
    for index in 0..length {
        let entry = profiles.get_element(activation, index as i32);
        let candidate = parse_profile(activation, entry)?;
        if best.is_none_or(|(best_rank, _)| candidate.0 < best_rank) {
            best = Some(candidate);
        }
    }
    if let Some((_, profile)) = best {
        stage3d.set_requesting_context3d(activation.gc(), profile);
    }
    Ok(Value::Undefined)
}

fn stage3d_add_event_listener<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let event_type = args
        .first()
        .copied()
        .unwrap_or(Value::Undefined)
        .coerce_to_string(activation)?;
    let listener = args
        .get(1)
        .and_then(|value| value.as_object_ignoring_clip())
        .filter(|listener| listener.as_function().is_some())
        .ok_or_else(|| throw_error(activation, "Event listener must be a function"))?;
    let registry_key = AvmString::new_utf8(activation.gc(), "_eventListeners");
    let registry = match this.get(registry_key, activation)? {
        Value::Object(registry) => registry,
        _ => {
            let object_proto = activation.prototypes().object;
            let registry = Object::new(activation.strings(), Some(object_proto));
            this.set(registry_key, registry, activation)?;
            registry
        }
    };
    let listeners = match registry.get(event_type, activation)? {
        Value::Object(listeners) => listeners,
        _ => {
            let listeners = ArrayBuilder::empty(activation);
            registry.set(event_type, listeners, activation)?;
            match registry.get(event_type, activation)? {
                Value::Object(listeners) => listeners,
                _ => return Ok(Value::Undefined),
            }
        }
    };

    let length = listeners.length(activation)?.max(0);
    for index in 0..length {
        if let Value::Object(existing) = listeners.get_element(activation, index)
            && existing.as_ptr() == listener.as_ptr()
        {
            return Ok(Value::Undefined);
        }
    }
    listeners.set_element(activation, length, Value::Object(listener))?;
    Ok(Value::Undefined)
}

fn stage3d_remove_event_listener<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let event_type = args
        .first()
        .copied()
        .unwrap_or(Value::Undefined)
        .coerce_to_string(activation)?;
    let Some(listener) = args
        .get(1)
        .and_then(|value| value.as_object_ignoring_clip())
    else {
        return Ok(Value::Undefined);
    };
    let registry_key = AvmString::new_utf8(activation.gc(), "_eventListeners");
    let Value::Object(registry) = this.get(registry_key, activation)? else {
        return Ok(Value::Undefined);
    };
    let Value::Object(listeners) = registry.get(event_type, activation)? else {
        return Ok(Value::Undefined);
    };

    let length = listeners.length(activation)?.max(0);
    for index in 0..length {
        if let Value::Object(existing) = listeners.get_element(activation, index)
            && existing.as_ptr() == listener.as_ptr()
        {
            listeners.set_element(activation, index, Value::Null)?;
            break;
        }
    }
    Ok(Value::Undefined)
}

fn dispatch_stage3d_context3d_create<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let registry_key = AvmString::new_utf8(activation.gc(), "_eventListeners");
    let Value::Object(registry) = this.get(registry_key, activation)? else {
        return Ok(Value::Undefined);
    };
    let event_type = AvmString::new_utf8(activation.gc(), "context3DCreate");
    let Value::Object(listeners) = registry.get(event_type, activation)? else {
        return Ok(Value::Undefined);
    };

    let mut callbacks = Vec::new();
    let length = listeners.length(activation)?.max(0);
    for index in 0..length {
        if let Value::Object(listener) = listeners.get_element(activation, index)
            && listener.as_function().is_some()
        {
            callbacks.push(listener);
        }
    }

    let object_proto = activation.prototypes().object;
    let event = Object::new(activation.strings(), Some(object_proto));
    let type_key = AvmString::new_utf8(activation.gc(), "type");
    let target_key = AvmString::new_utf8(activation.gc(), "target");
    let current_target_key = AvmString::new_utf8(activation.gc(), "currentTarget");
    let bubbles_key = AvmString::new_utf8(activation.gc(), "bubbles");
    let cancelable_key = AvmString::new_utf8(activation.gc(), "cancelable");
    let event_phase_key = AvmString::new_utf8(activation.gc(), "eventPhase");
    event.set(type_key, event_type, activation)?;
    event.set(target_key, this, activation)?;
    event.set(current_target_key, this, activation)?;
    event.set(bubbles_key, false, activation)?;
    event.set(cancelable_key, false, activation)?;
    event.set(event_phase_key, 2, activation)?;

    for callback in callbacks {
        callback.call(
            "[Stage3D Event Listener]",
            activation,
            Value::Object(callback),
            &[event.into()],
        )?;
    }
    Ok(Value::Undefined)
}

fn dispatch_stage3d_context3d_error<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let registry_key = AvmString::new_utf8(activation.gc(), "_eventListeners");
    let Value::Object(registry) = this.get(registry_key, activation)? else {
        return Ok(Value::Undefined);
    };
    let event_type = AvmString::new_utf8(activation.gc(), "error");
    let Value::Object(listeners) = registry.get(event_type, activation)? else {
        return Ok(Value::Undefined);
    };

    let mut callbacks = Vec::new();
    let length = listeners.length(activation)?.max(0);
    for index in 0..length {
        if let Value::Object(listener) = listeners.get_element(activation, index)
            && listener.as_function().is_some()
        {
            callbacks.push(listener);
        }
    }

    let object_proto = activation.prototypes().object;
    let event = Object::new(activation.strings(), Some(object_proto));
    let type_key = AvmString::new_utf8(activation.gc(), "type");
    let target_key = AvmString::new_utf8(activation.gc(), "target");
    let current_target_key = AvmString::new_utf8(activation.gc(), "currentTarget");
    let bubbles_key = AvmString::new_utf8(activation.gc(), "bubbles");
    let cancelable_key = AvmString::new_utf8(activation.gc(), "cancelable");
    let event_phase_key = AvmString::new_utf8(activation.gc(), "eventPhase");
    let text_key = AvmString::new_utf8(activation.gc(), "text");
    let error_id_key = AvmString::new_utf8(activation.gc(), "errorID");
    event.set(type_key, event_type, activation)?;
    event.set(target_key, this, activation)?;
    event.set(current_target_key, this, activation)?;
    event.set(bubbles_key, false, activation)?;
    event.set(cancelable_key, false, activation)?;
    event.set(event_phase_key, 2, activation)?;
    event.set(
        text_key,
        args.first().copied().unwrap_or(Value::Undefined),
        activation,
    )?;
    event.set(error_id_key, 0, activation)?;

    for callback in callbacks {
        callback.call(
            "[Stage3D Error Listener]",
            activation,
            Value::Object(callback),
            &[event.into()],
        )?;
    }
    Ok(Value::Undefined)
}

fn throw_error<'gc>(activation: &mut Activation<'_, 'gc>, message: &str) -> Error<'gc> {
    Error::ThrownValue(AvmString::new_utf8(activation.gc(), message).into())
}

fn get_byte_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    args: &[Value<'gc>],
    index: usize,
) -> Result<ByteArrayObject<'gc>, Error<'gc>> {
    let object = args.get_object(activation, index)?;
    if let NativeObject::ByteArray(byte_array) = object.native() {
        Ok(byte_array)
    } else {
        Err(throw_error(activation, "Parameter must be a ByteArray"))
    }
}

fn configure_back_buffer<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;

    let width = args.get_i32(activation, 0)?;
    let height = args.get_i32(activation, 1)?;
    if !(32..=16384).contains(&width) || !(32..=16384).contains(&height) {
        return Err(throw_error(
            activation,
            "Invalid Context3D back buffer size",
        ));
    }
    let anti_alias = args.get_value(2).coerce_to_u32(activation)?.min(16);
    let depth_and_stencil = args
        .get_optional(3)
        .is_none_or(|v| v.as_bool(activation.swf_version()));
    let wants_best_resolution = args
        .get_optional(4)
        .is_some_and(|v| v.as_bool(activation.swf_version()));
    let wants_best_resolution_on_browser_zoom = args
        .get_optional(5)
        .is_some_and(|v| v.as_bool(activation.swf_version()));

    context3d.configure_back_buffer(
        width as u32,
        height as u32,
        anti_alias,
        depth_and_stencil,
        wants_best_resolution,
        wants_best_resolution_on_browser_zoom,
    );
    Ok(Value::Undefined)
}

fn clear_context3d<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;

    let red = optional_f64(activation, args, 0, 0.0)?;
    let green = optional_f64(activation, args, 1, 0.0)?;
    let blue = optional_f64(activation, args, 2, 0.0)?;
    let alpha = optional_f64(activation, args, 3, 1.0)?;
    let depth = optional_f64(activation, args, 4, 1.0)?;
    let stencil = args
        .get_optional(5)
        .map(|v| v.coerce_to_u32(activation))
        .transpose()?
        .unwrap_or(0);
    let mask = args
        .get_optional(6)
        .map(|v| v.coerce_to_u32(activation))
        .transpose()?
        .unwrap_or(u32::MAX);

    context3d.set_clear(red, green, blue, alpha, depth, stencil, mask);
    Ok(Value::Undefined)
}

fn optional_f64<'gc>(
    activation: &mut Activation<'_, 'gc>,
    args: &[Value<'gc>],
    index: usize,
    default: f64,
) -> Result<f64, Error<'gc>> {
    args.get_optional(index)
        .map(|value| value.coerce_to_f64(activation))
        .transpose()
        .map(|value| value.unwrap_or(default))
}

fn process_deferred_stage3d<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Context3D(context3d) = this.native() {
        context3d.process_deferred_avm1_calls(activation)?;
    }
    Ok(Value::Undefined)
}

fn present_context3d<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Context3D(context3d) = this.native() {
        check_context3d_not_disposed(activation, context3d)?;
        context3d.present();
    }
    Ok(Value::Undefined)
}

fn dispose_context3d<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Context3D(context3d) = this.native() {
        if context3d.is_disposed() {
            return Ok(Value::Undefined);
        }
        let recreate = args
            .get_optional(0)
            .is_none_or(|value| value.as_bool(activation.swf_version()));
        let profile = context3d.with_context_3d(|ctx| ctx.profile());
        context3d.dispose();
        if recreate {
            context3d
                .stage3d()
                .set_requesting_context3d(activation.gc(), profile);
        } else {
            context3d.stage3d().clear_context3d(activation.gc());
        }
    }
    Ok(Value::Undefined)
}

fn context3d_driver_info<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let driver_info = context3d.with_context_3d(|ctx| ctx.driver_info());
    Ok(AvmString::new_utf8(activation.gc(), &driver_info).into())
}

fn context3d_enable_error_checking<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    Ok(context3d.enable_error_checking().into())
}

fn set_context3d_enable_error_checking<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Context3D(context3d) = this.native() {
        let enable = args
            .get(0)
            .copied()
            .unwrap_or(Value::Undefined)
            .as_bool(activation.swf_version());
        context3d.set_enable_error_checking(enable);
    }
    Ok(Value::Undefined)
}

fn max_back_buffer_width<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let max_width = context3d.with_context_3d(|ctx| ctx.max_back_buffer_width());
    Ok(max_width.into())
}

fn max_back_buffer_height<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let max_height = context3d.with_context_3d(|ctx| ctx.max_back_buffer_height());
    Ok(max_height.into())
}

fn context3d_profile<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let profile = context3d.with_context_3d(|ctx| ctx.profile());
    let profile = match profile {
        Context3DProfile::Baseline => "baseline",
        Context3DProfile::BaselineConstrained => "baselineConstrained",
        Context3DProfile::BaselineExtended => "baselineExtended",
        Context3DProfile::Standard => "standard",
        Context3DProfile::StandardConstrained => "standardConstrained",
        Context3DProfile::StandardExtended => "standardExtended",
    };
    Ok(AvmString::new_utf8(activation.gc(), profile).into())
}

fn back_buffer_width<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let (width, _) = context3d
        .with_context_3d(|ctx| ctx.back_buffer_size())
        .unwrap_or_default();
    Ok(width.into())
}

fn back_buffer_height<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let (_, height) = context3d
        .with_context_3d(|ctx| ctx.back_buffer_size())
        .unwrap_or_default();
    Ok(height.into())
}

fn draw_to_bitmap_data<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let Some(Value::Object(destination)) = args.first().copied() else {
        return Ok(Value::Undefined);
    };
    let NativeObject::BitmapData(destination_bitmap) = destination.native() else {
        return Ok(Value::Undefined);
    };

    let Some((source_width, source_height)) =
        context3d.with_context_3d(|ctx| ctx.back_buffer_size())
    else {
        return Ok(Value::Undefined);
    };
    if !context3d.with_context_3d(|ctx| ctx.buffers_cleared()) {
        let error = AvmString::new_utf8(
            activation.gc(),
            "All buffers need to be cleared every frame before drawing.",
        );
        return Err(Error::ThrownValue(error.into()));
    }
    context3d.with_context_3d(|ctx| ctx.flush());
    let Some(source_handle) = context3d.with_context_3d(|ctx| ctx.back_buffer_handle()) else {
        return Ok(Value::Undefined);
    };
    let mut commands = CommandList::new();
    commands.render_bitmap(
        source_handle,
        Transform::default(),
        false,
        PixelSnapping::Never,
        PixelRegion::for_whole_size(source_width, source_height),
    );
    let handle = destination_bitmap.bitmap_handle(activation.gc(), activation.context.renderer);
    let (destination, _) = destination_bitmap.overwrite_cpu_pixels_from_gpu(activation.gc());
    let mut write = destination.borrow_mut(activation.gc());
    let dirty_region = PixelRegion::for_whole_size(write.width(), write.height());
    let image = activation.context.renderer.render_offscreen(
        handle,
        commands,
        StageQuality::High,
        dirty_region,
    );
    activation.context.renderer.flush();
    if let Some(sync_handle) = image {
        write.set_gpu_dirty(activation.gc(), sync_handle, dirty_region);
    } else {
        let error = AvmString::new_utf8(
            activation.gc(),
            "Render backend does not support Context3D.drawToBitmapData",
        );
        return Err(Error::ThrownValue(error.into()));
    }
    drop(write);
    context3d.register_avm1_blocker(destination_bitmap, activation);
    Ok(Value::Undefined)
}

fn parse_buffer_usage<'gc>(
    activation: &mut Activation<'_, 'gc>,
    value: Option<&Value<'gc>>,
) -> Result<BufferUsage, Error<'gc>> {
    let Some(value) = value else {
        return Ok(BufferUsage::StaticDraw);
    };
    if matches!(value, Value::Undefined | Value::Null) {
        return Ok(BufferUsage::StaticDraw);
    }
    let usage = value.coerce_to_string(activation)?;
    if usage.as_wstr() == b"staticDraw" {
        Ok(BufferUsage::StaticDraw)
    } else if usage.as_wstr() == b"dynamicDraw" {
        Ok(BufferUsage::DynamicDraw)
    } else {
        Err(throw_error(activation, "Invalid Context3D buffer usage"))
    }
}

fn dispose_resource<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    match this.native() {
        NativeObject::VertexBuffer3D(buffer) => buffer.dispose(),
        NativeObject::IndexBuffer3D(buffer) => buffer.dispose(),
        NativeObject::Texture(texture) => texture.dispose(),
        _ => {}
    }
    Ok(Value::Undefined)
}

fn check_resource_not_disposed<'gc>(
    activation: &mut Activation<'_, 'gc>,
    disposed: bool,
    resource_name: &str,
) -> Result<(), Error<'gc>> {
    if disposed {
        Err(throw_error(
            activation,
            &format!("Cannot use disposed {resource_name}"),
        ))
    } else {
        Ok(())
    }
}

fn check_context3d_not_disposed<'gc>(
    activation: &mut Activation<'_, 'gc>,
    context3d: crate::avm2::object::Context3DObject<'gc>,
) -> Result<(), Error<'gc>> {
    check_resource_not_disposed(activation, context3d.is_disposed(), "Context3D")
}

fn dispose_program<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Program3D(program) = this.native() {
        program.dispose();
    }
    Ok(Value::Undefined)
}

fn create_index_buffer<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let num_indices = args.get_i32(activation, 0)?;
    if num_indices <= 0 {
        return Err(throw_error(
            activation,
            "Invalid Context3D index buffer size",
        ));
    }
    let _buffer_usage = parse_buffer_usage(activation, args.get(1))?;
    let avm2_object = {
        let mut avm2_activation = crate::avm2::Activation::from_nothing(activation.context);
        context3d
            .create_index_buffer(num_indices as u32, &mut avm2_activation)
            .as_object()
            .expect("Context3D.createIndexBuffer returns an object")
            .as_index_buffer()
            .expect("Context3D.createIndexBuffer returns an IndexBuffer3D")
    };
    let object_proto = class_prototype(activation, &["flash", "display3D", "IndexBuffer3D"])
        .unwrap_or_else(|| activation.prototypes().object);
    let proxy = Object::new_with_native(
        activation.strings(),
        Some(object_proto),
        NativeObject::IndexBuffer3D(avm2_object),
    );
    let mut decl_context = DeclContext::from_activation(activation);
    decl_context.define_properties_on(proxy, INDEX_BUFFER_PROXY_DECLS(&decl_context));
    Ok(proxy.into())
}

fn create_vertex_buffer<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let num_vertices = args.get_i32(activation, 0)?;
    let data32_per_vertex = args.get_i32(activation, 1)?;
    if num_vertices <= 0 || !(1..=64).contains(&data32_per_vertex) {
        return Err(throw_error(
            activation,
            "Invalid Context3D vertex buffer size",
        ));
    }
    let buffer_usage = parse_buffer_usage(activation, args.get(2))?;
    let avm2_object = {
        let mut avm2_activation = crate::avm2::Activation::from_nothing(activation.context);
        context3d
            .create_vertex_buffer(
                num_vertices as u32,
                data32_per_vertex as u8,
                buffer_usage,
                &mut avm2_activation,
            )
            .as_object()
            .expect("Context3D.createVertexBuffer returns an object")
            .as_vertex_buffer()
            .expect("Context3D.createVertexBuffer returns a VertexBuffer3D")
    };
    let object_proto = class_prototype(activation, &["flash", "display3D", "VertexBuffer3D"])
        .unwrap_or_else(|| activation.prototypes().object);
    let proxy = Object::new_with_native(
        activation.strings(),
        Some(object_proto),
        NativeObject::VertexBuffer3D(avm2_object),
    );
    let mut decl_context = DeclContext::from_activation(activation);
    decl_context.define_properties_on(proxy, VERTEX_BUFFER_PROXY_DECLS(&decl_context));
    Ok(proxy.into())
}

fn upload_vertex_buffer_from_vector<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::VertexBuffer3D(buffer) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_resource_not_disposed(activation, buffer.is_disposed(), "VertexBuffer3D")?;
    let data = args.get_object(activation, 0)?;
    let start_vertex = args.get_i32(activation, 1)?;
    let num_vertices = args.get_i32(activation, 2)?;
    if start_vertex < 0 || num_vertices < 0 {
        return Err(throw_error(
            activation,
            "Invalid VertexBuffer3D upload range",
        ));
    }
    let start_vertex = start_vertex as usize;
    let num_vertices = num_vertices as usize;
    let values_to_upload = num_vertices.saturating_mul(buffer.data32_per_vertex() as usize);
    let length = data.length(activation)?.max(0) as usize;
    if length < values_to_upload {
        return Err(throw_error(activation, "Bad input size."));
    }
    let mut data_f32 = Vec::with_capacity(values_to_upload);
    for index in 0..values_to_upload {
        data_f32.push(
            data.get_element(activation, index as i32)
                .coerce_to_f64(activation)? as f32,
        );
    }
    let data_bytes = bytemuck::cast_slice::<f32, u8>(&data_f32);
    buffer.context3d().upload_vertex_buffer_data(
        buffer,
        data_bytes,
        start_vertex,
        buffer.data32_per_vertex(),
    );
    Ok(Value::Undefined)
}

fn upload_vertex_buffer_from_byte_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::VertexBuffer3D(buffer) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_resource_not_disposed(activation, buffer.is_disposed(), "VertexBuffer3D")?;
    let data = get_byte_array(activation, args, 0)?;
    let byte_offset = args.get_u32(activation, 1)?;
    let start_vertex = args.get_u32(activation, 2)?;
    let num_vertices = args.get_u32(activation, 3)?;
    let byte_count = (num_vertices as usize)
        .checked_mul(4)
        .and_then(|count| count.checked_mul(buffer.data32_per_vertex() as usize))
        .ok_or_else(|| throw_error(activation, "Bad input size."))?;
    let storage = data.storage();
    let bytes = storage
        .read_at(byte_count, byte_offset as usize)
        .map_err(|_| throw_error(activation, "Bad input size."))?;
    buffer.context3d().upload_vertex_buffer_data(
        buffer,
        bytes,
        start_vertex as usize,
        buffer.data32_per_vertex(),
    );
    Ok(Value::Undefined)
}

fn upload_index_buffer_from_vector<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::IndexBuffer3D(buffer) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_resource_not_disposed(activation, buffer.is_disposed(), "IndexBuffer3D")?;
    let data = args.get_object(activation, 0)?;
    let start_offset = args.get_i32(activation, 1)?;
    let count = args.get_i32(activation, 2)?;
    if start_offset < 0 || count < 0 {
        return Err(throw_error(
            activation,
            "Invalid IndexBuffer3D upload range",
        ));
    }
    let start_offset = start_offset as usize;
    let count = count as usize;
    let length = data.length(activation)?.max(0) as usize;
    if length < count {
        return Err(throw_error(activation, "Bad input size."));
    }
    buffer.set_count(count);
    let mut indices = Vec::with_capacity(count);
    for index in 0..count {
        indices.push(
            data.get_element(activation, index as i32)
                .coerce_to_u32(activation)? as u16,
        );
    }
    let data_bytes = bytemuck::cast_slice::<u16, u8>(&indices);
    buffer
        .context3d()
        .upload_index_buffer_data(buffer, data_bytes, start_offset);
    Ok(Value::Undefined)
}

fn upload_index_buffer_from_byte_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::IndexBuffer3D(buffer) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_resource_not_disposed(activation, buffer.is_disposed(), "IndexBuffer3D")?;
    let data = get_byte_array(activation, args, 0)?;
    let byte_offset = args.get_u32(activation, 1)?;
    let start_offset = args.get_u32(activation, 2)?;
    let count = args.get_u32(activation, 3)?;
    let byte_count = (count as usize)
        .checked_mul(2)
        .ok_or_else(|| throw_error(activation, "Bad input size."))?;
    let storage = data.storage();
    let bytes = storage
        .read_at(byte_count, byte_offset as usize)
        .map_err(|_| throw_error(activation, "Bad input size."))?;
    buffer
        .context3d()
        .upload_index_buffer_data(buffer, bytes, start_offset as usize);
    Ok(Value::Undefined)
}

fn create_program<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let program = {
        let mut avm2_activation = crate::avm2::Activation::from_nothing(activation.context);
        context3d
            .create_program(&mut avm2_activation)
            .as_object()
            .expect("Context3D.createProgram returns an object")
            .as_program_3d()
            .expect("Context3D.createProgram returns a Program3D")
    };
    let object_proto = class_prototype(activation, &["flash", "display3D", "Program3D"])
        .unwrap_or_else(|| activation.prototypes().object);
    let proxy = Object::new_with_native(
        activation.strings(),
        Some(object_proto),
        NativeObject::Program3D(program),
    );
    let mut decl_context = DeclContext::from_activation(activation);
    decl_context.define_properties_on(proxy, PROGRAM3D_PROXY_DECLS(&decl_context));
    Ok(proxy.into())
}

fn parse_context3d_enum<'gc, T: FromWStr>(
    activation: &mut Activation<'_, 'gc>,
    value: Option<&Value<'gc>>,
    param_name: &str,
) -> Result<T, Error<'gc>> {
    let text = value
        .unwrap_or(&Value::Undefined)
        .coerce_to_string(activation)?;
    text.parse()
        .map_err(|_| throw_error(activation, &format!("Invalid Context3D {param_name}")))
}

fn parse_optional_context3d_enum<'gc, T: FromWStr>(
    activation: &mut Activation<'_, 'gc>,
    value: Option<&Value<'gc>>,
    default: T,
    param_name: &str,
) -> Result<T, Error<'gc>> {
    match value {
        None | Some(Value::Undefined) => Ok(default),
        Some(value) => parse_context3d_enum(activation, Some(value), param_name),
    }
}

fn wrap_texture_proxy<'gc>(
    activation: &mut Activation<'_, 'gc>,
    texture: crate::avm2::object::TextureObject<'gc>,
    is_rectangle: bool,
) -> Value<'gc> {
    let object_proto = activation.prototypes().object;
    let proxy = Object::new_with_native(
        activation.strings(),
        Some(object_proto),
        NativeObject::Texture(texture),
    );
    let listeners = Object::new(activation.strings(), Some(object_proto));
    let listeners_key = AvmString::new_utf8(activation.gc(), "_eventListeners");
    proxy.define_value(
        activation.gc(),
        listeners_key,
        listeners.into(),
        crate::avm1::property::Attribute::DONT_ENUM,
    );
    let mut decl_context = DeclContext::from_activation(activation);
    if is_rectangle {
        decl_context.define_properties_on(proxy, RECTANGLE_TEXTURE_PROXY_DECLS(&decl_context));
    } else {
        decl_context.define_properties_on(proxy, TEXTURE_PROXY_DECLS(&decl_context));
    }
    proxy.into()
}

fn context3d_supports_video_texture<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(false.into())
}

fn create_video_texture<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "Context3D", "createVideoTexture");
    Ok(Value::Null)
}

fn create_texture<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let width = args.get_i32(activation, 0)?;
    let height = args.get_i32(activation, 1)?;
    if !(1..=16384).contains(&width) || !(1..=16384).contains(&height) {
        return Err(throw_error(activation, "Invalid Context3D texture size"));
    }
    let format: Context3DTextureFormat =
        parse_context3d_enum(activation, args.get(2), "textureFormat")?;
    let optimize_for_render_to_texture = args
        .get(3)
        .copied()
        .unwrap_or(Value::Undefined)
        .as_bool(activation.swf_version());
    let streaming_levels = args
        .get_optional(4)
        .map(|value| value.coerce_to_i32(activation))
        .transpose()?
        .unwrap_or(0);
    if streaming_levels < 0 {
        return Err(throw_error(
            activation,
            "Invalid Context3D streaming levels",
        ));
    }
    let texture = {
        let mut avm2_activation = crate::avm2::Activation::from_nothing(activation.context);
        let class = avm2_activation.avm2().classes().texture;
        context3d
            .create_texture(
                width as u32,
                height as u32,
                format,
                optimize_for_render_to_texture,
                streaming_levels as u32,
                class,
                &mut avm2_activation,
            )
            .map_err(|error| {
                throw_error(
                    activation,
                    &format!("Context3D.createTexture failed: {error:?}"),
                )
            })?
            .as_object()
            .expect("Context3D.createTexture returns an object")
            .as_texture()
            .expect("Context3D.createTexture returns a Texture")
    };
    Ok(wrap_texture_proxy(activation, texture, false))
}

fn create_rectangle_texture<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let width = args.get_i32(activation, 0)?;
    let height = args.get_i32(activation, 1)?;
    if !(1..=16384).contains(&width) || !(1..=16384).contains(&height) {
        return Err(throw_error(activation, "Invalid Context3D texture size"));
    }
    let format: Context3DTextureFormat =
        parse_context3d_enum(activation, args.get(2), "textureFormat")?;
    let optimize = args
        .get(3)
        .copied()
        .unwrap_or(Value::Undefined)
        .as_bool(activation.swf_version());
    let texture = {
        let mut avm2_activation = crate::avm2::Activation::from_nothing(activation.context);
        let class = avm2_activation.avm2().classes().rectangletexture;
        context3d
            .create_texture(
                width as u32,
                height as u32,
                format,
                optimize,
                0,
                class,
                &mut avm2_activation,
            )
            .map_err(|error| {
                throw_error(
                    activation,
                    &format!("Context3D.createRectangleTexture failed: {error:?}"),
                )
            })?
            .as_object()
            .expect("createRectangleTexture returns object")
            .as_texture()
            .expect("createRectangleTexture returns Texture")
    };
    Ok(wrap_texture_proxy(activation, texture, true))
}

fn create_cube_texture<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let size = args.get_i32(activation, 0)?;
    if !(1..=16384).contains(&size) {
        return Err(throw_error(activation, "Invalid Context3D texture size"));
    }
    let format: Context3DTextureFormat =
        parse_context3d_enum(activation, args.get(1), "textureFormat")?;
    let optimize = args
        .get(2)
        .copied()
        .unwrap_or(Value::Undefined)
        .as_bool(activation.swf_version());
    let streaming_levels = args
        .get_optional(3)
        .map(|value| value.coerce_to_i32(activation))
        .transpose()?
        .unwrap_or(0);
    if streaming_levels < 0 {
        return Err(throw_error(
            activation,
            "Invalid Context3D streaming levels",
        ));
    }
    let texture = {
        let mut avm2_activation = crate::avm2::Activation::from_nothing(activation.context);
        context3d
            .create_cube_texture(
                size as u32,
                format,
                optimize,
                streaming_levels as u32,
                &mut avm2_activation,
            )
            .map_err(|error| {
                throw_error(
                    activation,
                    &format!("Context3D.createCubeTexture failed: {error:?}"),
                )
            })?
            .as_object()
            .expect("createCubeTexture returns object")
            .as_texture()
            .expect("createCubeTexture returns Texture")
    };
    Ok(wrap_texture_proxy(activation, texture, false))
}

fn upload_texture_from_bitmap_data<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Texture(texture) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_resource_not_disposed(activation, texture.is_disposed(), "Texture")?;
    let is_cube = texture.is_cube();
    let Some(Value::Object(source)) = args.first().copied() else {
        return Ok(Value::Undefined);
    };
    let NativeObject::BitmapData(source) = source.native() else {
        return Ok(Value::Undefined);
    };
    let mip_index = if is_cube { 2 } else { 1 };
    let mip_level = args
        .get_optional(mip_index)
        .map(|value| value.coerce_to_u32(activation))
        .transpose()?
        .unwrap_or(0);
    let side = if is_cube {
        let side = args
            .get_optional(1)
            .map(|value| value.coerce_to_i32(activation))
            .transpose()?
            .unwrap_or(0);
        if !(0..6).contains(&side) {
            return Err(throw_error(
                activation,
                "Invalid Context3D cube texture side",
            ));
        }
        side as u32
    } else {
        0
    };
    let handle = texture.handle();
    let (mip_width, mip_height) =
        texture_mip_dimensions(activation, handle.width(), handle.height(), mip_level)?;
    if source.width() > mip_width || source.height() > mip_height {
        return Err(throw_error(
            activation,
            "BitmapData dimensions exceed Texture mip dimensions",
        ));
    }
    texture.context3d().upload_bitmapdata_to_texture(
        source,
        handle,
        side,
        mip_level,
        activation.gc(),
        activation.context.renderer,
    );
    Ok(Value::Undefined)
}

fn upload_texture_from_byte_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Texture(texture) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_resource_not_disposed(activation, texture.is_disposed(), "Texture")?;
    let data = get_byte_array(activation, args, 0)?;
    let byte_offset = args.get_u32(activation, 1)?;

    let is_cube = texture.is_cube();
    let side = if is_cube {
        let side = args.get_u32(activation, 2)?;
        if side > 5 {
            return Err(throw_error(
                activation,
                "Invalid Context3D cube texture side",
            ));
        }
        side
    } else {
        0
    };
    let mip_level_index = if is_cube { 3 } else { 2 };
    let mip_level = args
        .get_optional(mip_level_index)
        .map(|value| value.coerce_to_u32(activation))
        .transpose()?
        .unwrap_or(0);
    if !matches!(texture.original_format(), Context3DTextureFormat::Bgra) {
        tracing::warn!(
            "Context3D Texture.uploadFromByteArray with unsupported format: {:?}",
            texture.original_format()
        );
        return Ok(Value::Undefined);
    }

    let handle = texture.handle();
    let (width, height) =
        texture_mip_dimensions(activation, handle.width(), handle.height(), mip_level)?;
    let pixel_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| throw_error(activation, "Invalid Context3D texture size"))?;
    let byte_count = pixel_count
        .checked_mul(4)
        .ok_or_else(|| throw_error(activation, "Invalid Context3D texture size"))?;
    let storage = data.storage();
    let bytes = storage
        .read_at(byte_count, byte_offset as usize)
        .map_err(|_| throw_error(activation, "Bad input size."))?;
    let colors = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| Color::rgba(chunk[2], chunk[1], chunk[0], chunk[3]))
        .collect();
    let bitmap_data =
        BitmapData::new_with_pixels(activation.context.gc_context, width, height, true, colors);
    let bitmap_data = bitmap_data.sync(activation.context.renderer);
    let bitmap_data = bitmap_data.borrow();
    texture
        .context3d()
        .copy_bitmapdata_to_texture(&bitmap_data, handle, side, mip_level);
    Ok(Value::Undefined)
}

fn upload_compressed_texture_from_byte_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Texture(texture) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_resource_not_disposed(activation, texture.is_disposed(), "Texture")?;
    let data = get_byte_array(activation, args, 0)?;
    let byte_array_offset = args.get_u32(activation, 1)?;
    let async_upload = args
        .get(2)
        .copied()
        .unwrap_or(Value::Undefined)
        .as_bool(activation.swf_version());

    if async_upload {
        let copied_bytes = data.storage().bytes().to_vec();
        let storage = ByteArrayStorage::from_vec(activation.context, copied_bytes);
        let copied_data = ByteArrayObject::from_storage(activation.context, storage);
        let object_proto = activation.prototypes().object;
        let copied_data_proxy = Object::new_with_native(
            activation.strings(),
            Some(object_proto),
            NativeObject::ByteArray(copied_data),
        );
        let callback_method =
            AvmString::new_utf8(activation.gc(), "_completeAsyncCompressedTextureUpload");
        let callback = TimerCallback::Avm1Method {
            this,
            method_name: callback_method,
            params: vec![byte_array_offset.into(), copied_data_proxy.into()],
        };
        let gc_context = activation.gc();
        activation
            .context
            .timers
            .add_timer_with_id(gc_context, callback, 0, true);
        return Ok(Value::Undefined);
    }

    upload_compressed_texture_data(activation, texture, data, byte_array_offset as usize)?;
    Ok(Value::Undefined)
}

fn complete_async_compressed_texture_upload<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Texture(texture) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_resource_not_disposed(activation, texture.is_disposed(), "Texture")?;
    let byte_array_offset = args.get_u32(activation, 0)? as usize;
    let data = get_byte_array(activation, args, 1)?;
    if upload_compressed_texture_data(activation, texture, data, byte_array_offset)? {
        let event_type = AvmString::new_utf8(activation.gc(), "textureReady");
        dispatch_texture_event(activation, this, event_type)?;
    }
    Ok(Value::Undefined)
}

fn upload_compressed_texture_data<'gc>(
    activation: &mut Activation<'_, 'gc>,
    texture: crate::avm2::object::TextureObject<'gc>,
    data: ByteArrayObject<'gc>,
    byte_array_offset: usize,
) -> Result<bool, Error<'gc>> {
    let supported_format = if texture.is_cube() {
        matches!(texture.original_format(), Context3DTextureFormat::Bgra)
    } else {
        matches!(
            texture.original_format(),
            Context3DTextureFormat::Bgra | Context3DTextureFormat::CompressedAlpha
        )
    };
    if !supported_format {
        tracing::warn!(
            "Context3D Texture.uploadCompressedTextureFromByteArray with unsupported format: {:?}",
            texture.original_format()
        );
        return Ok(false);
    }

    let data: crate::avm2::object::Object<'gc> = data.into();
    let mut avm2_activation = crate::avm2::Activation::from_nothing(activation.context);
    crate::avm2::globals::flash::display3D::textures::atf_jpegxr::do_compressed_upload(
        &mut avm2_activation,
        texture,
        data,
        byte_array_offset,
        texture.is_cube(),
    )
    .map_err(|error| {
        throw_error(
            activation,
            &format!("Compressed texture upload failed: {error:?}"),
        )
    })?;
    Ok(true)
}

fn texture_add_event_listener<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let event_type = args
        .get(0)
        .unwrap_or(&Value::Undefined)
        .coerce_to_string(activation)?;
    let listener = args
        .get(1)
        .and_then(|value| value.as_object_ignoring_clip())
        .filter(|listener| listener.as_function().is_some())
        .ok_or_else(|| throw_error(activation, "Event listener must be a function"))?;
    let registry_key = AvmString::new_utf8(activation.gc(), "_eventListeners");
    let Value::Object(registry) = this.get(registry_key, activation)? else {
        return Ok(Value::Undefined);
    };
    let listeners = match registry.get(event_type, activation)? {
        Value::Object(listeners) => listeners,
        _ => {
            let listeners = ArrayBuilder::empty(activation);
            registry.set(event_type, listeners, activation)?;
            match registry.get(event_type, activation)? {
                Value::Object(listeners) => listeners,
                _ => return Ok(Value::Undefined),
            }
        }
    };

    let listener_value = Value::Object(listener);
    let length = listeners.length(activation)?.max(0);
    for index in 0..length {
        if let Value::Object(existing) = listeners.get_element(activation, index)
            && existing.as_ptr() == listener.as_ptr()
        {
            return Ok(Value::Undefined);
        }
    }
    listeners.set_element(activation, length, listener_value)?;
    Ok(Value::Undefined)
}

fn texture_remove_event_listener<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let event_type = args
        .get(0)
        .unwrap_or(&Value::Undefined)
        .coerce_to_string(activation)?;
    let Some(listener) = args
        .get(1)
        .and_then(|value| value.as_object_ignoring_clip())
    else {
        return Ok(Value::Undefined);
    };
    let registry_key = AvmString::new_utf8(activation.gc(), "_eventListeners");
    let Value::Object(registry) = this.get(registry_key, activation)? else {
        return Ok(Value::Undefined);
    };
    let Value::Object(listeners) = registry.get(event_type, activation)? else {
        return Ok(Value::Undefined);
    };

    let length = listeners.length(activation)?.max(0);
    for index in 0..length {
        if let Value::Object(existing) = listeners.get_element(activation, index)
            && existing.as_ptr() == listener.as_ptr()
        {
            listeners.set_element(activation, index, Value::Null)?;
            break;
        }
    }
    Ok(Value::Undefined)
}

fn dispatch_texture_event<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    event_type: AvmString<'gc>,
) -> Result<(), Error<'gc>> {
    let registry_key = AvmString::new_utf8(activation.gc(), "_eventListeners");
    let Value::Object(registry) = this.get(registry_key, activation)? else {
        return Ok(());
    };
    let Value::Object(listeners) = registry.get(event_type, activation)? else {
        return Ok(());
    };

    let mut callbacks = Vec::new();
    let length = listeners.length(activation)?.max(0);
    for index in 0..length {
        if let Value::Object(listener) = listeners.get_element(activation, index)
            && listener.as_function().is_some()
        {
            callbacks.push(listener);
        }
    }

    let object_proto = activation.prototypes().object;
    let event = Object::new(activation.strings(), Some(object_proto));
    let type_key = AvmString::new_utf8(activation.gc(), "type");
    event.set(type_key, event_type, activation)?;
    let target_key = AvmString::new_utf8(activation.gc(), "target");
    event.set(target_key, this, activation)?;
    let current_target_key = AvmString::new_utf8(activation.gc(), "currentTarget");
    event.set(current_target_key, this, activation)?;
    let bubbles_key = AvmString::new_utf8(activation.gc(), "bubbles");
    event.set(bubbles_key, false, activation)?;
    let cancelable_key = AvmString::new_utf8(activation.gc(), "cancelable");
    event.set(cancelable_key, false, activation)?;
    let event_phase_key = AvmString::new_utf8(activation.gc(), "eventPhase");
    event.set(event_phase_key, 2, activation)?;

    for callback in callbacks {
        callback.call(
            "[Texture Event Listener]",
            activation,
            Value::Object(callback),
            &[event.into()],
        )?;
    }
    Ok(())
}

fn texture_mip_dimensions<'gc>(
    activation: &mut Activation<'_, 'gc>,
    width: u32,
    height: u32,
    mip_level: u32,
) -> Result<(u32, u32), Error<'gc>> {
    let mip_level_count = u32::BITS - width.max(height).leading_zeros();
    if mip_level >= mip_level_count {
        return Err(throw_error(
            activation,
            "Invalid Context3D texture mip level",
        ));
    }

    Ok(((width >> mip_level).max(1), (height >> mip_level).max(1)))
}

fn upload_program<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Program3D(program) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_resource_not_disposed(activation, program.is_disposed(), "Program3D")?;
    let vertex_data = args.get_object(activation, 0)?;
    let fragment_data = args.get_object(activation, 1)?;
    let vertex_shader = program_data_to_bytes(activation, vertex_data)?;
    let fragment_shader = program_data_to_bytes(activation, fragment_data)?;
    if let Err(error) = program
        .context3d()
        .upload_shaders(program, vertex_shader, fragment_shader)
    {
        let error = AvmString::new_utf8(
            activation.gc(),
            format!("Program3D.upload failed: {error:?}"),
        );
        return Err(Error::ThrownValue(error.into()));
    }
    Ok(Value::Undefined)
}

fn program_data_to_bytes<'gc>(
    activation: &mut Activation<'_, 'gc>,
    data: Object<'gc>,
) -> Result<Vec<u8>, Error<'gc>> {
    if let NativeObject::ByteArray(byte_array) = data.native() {
        return Ok(byte_array.storage().bytes().to_vec());
    }

    array_to_bytes(activation, data)
}

fn array_to_bytes<'gc>(
    activation: &mut Activation<'_, 'gc>,
    array: Object<'gc>,
) -> Result<Vec<u8>, Error<'gc>> {
    let length = array.length(activation)?.max(0) as usize;
    let mut bytes = Vec::with_capacity(length);
    for index in 0..length {
        bytes.push(
            array
                .get_element(activation, index as i32)
                .coerce_to_u32(activation)? as u8,
        );
    }
    Ok(bytes)
}

fn set_program<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Context3D(context3d) = this.native() {
        check_context3d_not_disposed(activation, context3d)?;
        let program = match args.first().copied() {
            Some(Value::Object(program)) => match program.native() {
                NativeObject::Program3D(program) => {
                    check_resource_not_disposed(activation, program.is_disposed(), "Program3D")?;
                    if program.shader_module_handle().borrow().is_some() {
                        Some(program)
                    } else {
                        let error = AvmString::new_utf8(
                            activation.gc(),
                            "Program3D has no successfully uploaded shaders",
                        );
                        return Err(Error::ThrownValue(error.into()));
                    }
                }
                _ => None,
            },
            _ => None,
        };
        context3d.set_program(program);
    }
    Ok(Value::Undefined)
}

fn set_texture_at<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let sampler = args.get_i32(activation, 0)?;
    let sampler = checked_sampler_index(activation, sampler)?;
    let texture = match args.get(1).copied() {
        Some(Value::Object(texture)) => match texture.native() {
            NativeObject::Texture(texture) => {
                check_resource_not_disposed(activation, texture.is_disposed(), "Texture")?;
                Some(texture)
            }
            _ => None,
        },
        _ => None,
    };
    let handle = texture.map(|texture| texture.handle());
    let is_cube = texture.is_some_and(|texture| texture.is_cube());
    context3d.set_texture_at(sampler, handle, is_cube);
    Ok(Value::Undefined)
}

fn set_sampler_state_at<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let sampler = args.get_i32(activation, 0)?;
    let sampler = checked_sampler_index(activation, sampler)?;
    let wrap: Context3DWrapMode = parse_context3d_enum(activation, args.get(1), "wrap")?;
    let filter: Context3DTextureFilter = parse_context3d_enum(activation, args.get(2), "filter")?;
    let mip_filter = if let Some(mip_filter) = args.get_optional(3) {
        let mip_filter = mip_filter.coerce_to_string(activation)?;
        let mip_filter = mip_filter.as_wstr();
        if mip_filter == b"mipnone" {
            Context3DMipFilter::None
        } else if mip_filter == b"mipnearest" {
            Context3DMipFilter::Nearest
        } else if mip_filter == b"miplinear" {
            Context3DMipFilter::Linear
        } else {
            return Err(throw_error(activation, "Invalid Context3D mipfilter"));
        }
    } else {
        Context3DMipFilter::None
    };
    context3d.set_sampler_state_at_with_mip_filter(sampler, wrap, filter, mip_filter);
    Ok(Value::Undefined)
}

fn checked_sampler_index<'gc>(
    activation: &mut Activation<'_, 'gc>,
    sampler: i32,
) -> Result<u32, Error<'gc>> {
    if !(0..8).contains(&sampler) {
        let error = AvmString::new_utf8(activation.gc(), "Invalid Context3D sampler index");
        return Err(Error::ThrownValue(error.into()));
    }
    Ok(sampler as u32)
}

fn set_render_to_texture<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let Some(Value::Object(texture)) = args.first().copied() else {
        return Ok(Value::Undefined);
    };
    let NativeObject::Texture(texture) = texture.native() else {
        return Ok(Value::Undefined);
    };
    check_resource_not_disposed(activation, texture.is_disposed(), "Texture")?;
    let enable_depth_and_stencil = args
        .get(1)
        .copied()
        .unwrap_or(Value::Undefined)
        .as_bool(activation.swf_version());
    let anti_alias = args.get_i32(activation, 2)?;
    if anti_alias < 0 {
        return Err(throw_error(activation, "Invalid Context3D antiAlias value"));
    }
    let anti_alias = anti_alias as u32;
    let surface_selector = args.get_i32(activation, 3)? as u32;
    if (texture.is_cube() && surface_selector > 5) || (!texture.is_cube() && surface_selector != 0)
    {
        let error = AvmString::new_utf8(
            activation.gc(),
            "Invalid Context3D texture surface selector",
        );
        return Err(Error::ThrownValue(error.into()));
    }
    context3d.set_render_to_texture(
        texture.handle(),
        enable_depth_and_stencil,
        anti_alias,
        surface_selector,
    );
    Ok(Value::Undefined)
}

fn set_render_to_back_buffer<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Context3D(context3d) = this.native() {
        check_context3d_not_disposed(activation, context3d)?;
        context3d.set_render_to_back_buffer();
    }
    Ok(Value::Undefined)
}

fn set_scissor_rectangle<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let rectangle = args
        .try_get_object(activation, 0)?
        .map(|object| crate::avm1::globals::movie_clip::object_to_rectangle(activation, object))
        .transpose()?
        .flatten();
    context3d.set_scissor_rectangle(rectangle);
    Ok(Value::Undefined)
}

fn set_stencil_actions<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let triangle_face = parse_optional_context3d_enum(
        activation,
        args.get(0),
        Context3DTriangleFace::FrontAndBack,
        "triangleFace",
    )?;
    let compare_mode = parse_optional_context3d_enum(
        activation,
        args.get(1),
        Context3DCompareMode::Always,
        "compareMode",
    )?;
    let on_both_pass = parse_optional_context3d_enum(
        activation,
        args.get(2),
        Context3DStencilAction::Keep,
        "actionOnBothPass",
    )?;
    let on_depth_fail = parse_optional_context3d_enum(
        activation,
        args.get(3),
        Context3DStencilAction::Keep,
        "actionOnDepthFail",
    )?;
    let on_depth_pass_stencil_fail = parse_optional_context3d_enum(
        activation,
        args.get(4),
        Context3DStencilAction::Keep,
        "actionOnDepthPassStencilFail",
    )?;
    context3d.set_stencil_actions(
        triangle_face,
        compare_mode,
        on_both_pass,
        on_depth_fail,
        on_depth_pass_stencil_fail,
    );
    Ok(Value::Undefined)
}

fn set_stencil_reference_value<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let reference_value = args.get_i32(activation, 0)? as u32;
    let read_mask = args
        .get_optional(1)
        .map(|value| value.coerce_to_u32(activation))
        .transpose()?
        .unwrap_or(255);
    let write_mask = args
        .get_optional(2)
        .map(|value| value.coerce_to_u32(activation))
        .transpose()?
        .unwrap_or(255);
    context3d.set_stencil_reference_value(reference_value, read_mask, write_mask);
    Ok(Value::Undefined)
}

fn set_program_constants_from_vector<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let program_type: ProgramType = parse_context3d_enum(activation, args.get(0), "programType")?;
    let first_register = args.get_i32(activation, 1)? as u32;
    let vector = args.get_object(activation, 2)?;
    let num_registers = args
        .get_optional(3)
        .map(|value| value.coerce_to_i32(activation))
        .transpose()?
        .unwrap_or(-1);
    let length = vector.length(activation)?.max(0) as usize;
    let value_count = if num_registers != -1 {
        let required = (num_registers as usize).saturating_mul(4);
        if length < required {
            return Err(throw_error(activation, "Bad input size."));
        }
        required
    } else {
        length
    };
    check_program_constant_range(activation, &program_type, first_register, value_count)?;
    let mut raw_data = Vec::with_capacity(value_count);
    for index in 0..value_count {
        let value = vector
            .get_element(activation, index as i32)
            .coerce_to_f64(activation)? as f32;
        raw_data.push(value.to_le_bytes());
    }
    context3d.set_program_constants(program_type, first_register, &raw_data);
    Ok(Value::Undefined)
}

fn set_program_constants_from_byte_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let program_type: ProgramType = parse_context3d_enum(activation, args.get(0), "programType")?;
    let first_register = args.get_u32(activation, 1)?;
    let num_registers = args.get_i32(activation, 2)?;
    if num_registers < 0 {
        return Err(throw_error(
            activation,
            "Invalid program constant register count",
        ));
    }
    let data = get_byte_array(activation, args, 3)?;
    let byte_offset = args.get_u32(activation, 4)?;

    let value_count = (num_registers as usize)
        .checked_mul(4)
        .ok_or_else(|| throw_error(activation, "Bad input size."))?;
    check_program_constant_range(activation, &program_type, first_register, value_count)?;
    let byte_count = value_count
        .checked_mul(4)
        .ok_or_else(|| throw_error(activation, "Bad input size."))?;
    let storage = data.storage();
    let bytes = storage
        .read_at(byte_count, byte_offset as usize)
        .map_err(|_| throw_error(activation, "Bad input size."))?;
    let raw_data = bytes.as_chunks::<4>().0;
    context3d.set_program_constants(program_type, first_register, raw_data);
    Ok(Value::Undefined)
}

fn set_program_constants_from_matrix<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let NativeObject::Context3D(context3d) = this.native() else {
        return Ok(Value::Undefined);
    };
    check_context3d_not_disposed(activation, context3d)?;
    let program_type: ProgramType = parse_context3d_enum(activation, args.get(0), "programType")?;
    let first_register = args.get_i32(activation, 1)? as u32;
    let matrix = args.get_object(activation, 2)?;
    let raw_data_name = AvmString::new_utf8(activation.gc(), "rawData");
    let Value::Object(raw_data) = matrix.get(raw_data_name, activation)? else {
        return Err(throw_error(activation, "Invalid Context3D matrix"));
    };
    let length = raw_data.length(activation)?.max(0) as usize;
    if length < 16 {
        return Err(throw_error(activation, "Bad input size."));
    }
    check_program_constant_range(activation, &program_type, first_register, 16)?;
    let mut values = Vec::with_capacity(16);
    for index in 0..16 {
        values.push(
            raw_data
                .get_element(activation, index)
                .coerce_to_f64(activation)? as f32,
        );
    }
    if args
        .get(3)
        .copied()
        .unwrap_or(Value::Undefined)
        .as_bool(activation.swf_version())
    {
        for row in 0..4 {
            for column in (row + 1)..4 {
                values.swap(row * 4 + column, column * 4 + row);
            }
        }
    }
    let raw_data: Vec<[u8; 4]> = values.into_iter().map(f32::to_le_bytes).collect();
    context3d.set_program_constants(program_type, first_register, &raw_data);
    Ok(Value::Undefined)
}

fn check_program_constant_range<'gc>(
    activation: &mut Activation<'_, 'gc>,
    program_type: &ProgramType,
    first_register: u32,
    value_count: usize,
) -> Result<(), Error<'gc>> {
    let max_registers: u32 = match program_type {
        ProgramType::Vertex => 128,
        ProgramType::Fragment => 28,
    };
    let available_values = max_registers
        .saturating_sub(first_register)
        .saturating_mul(4) as usize;
    if first_register > max_registers || value_count > available_values {
        let error = AvmString::new_utf8(activation.gc(), "Program constants are out of range");
        return Err(Error::ThrownValue(error.into()));
    }
    Ok(())
}

fn set_vertex_buffer_at<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Context3D(context3d) = this.native() {
        check_context3d_not_disposed(activation, context3d)?;
        let index = args.get_i32(activation, 0)?;
        if !(0..8).contains(&index) {
            return Err(throw_error(
                activation,
                "Invalid Context3D vertex attribute index",
            ));
        }
        let buffer = match args.get(1).copied() {
            Some(Value::Object(buffer)) => match buffer.native() {
                NativeObject::VertexBuffer3D(buffer) => {
                    check_resource_not_disposed(
                        activation,
                        buffer.is_disposed(),
                        "VertexBuffer3D",
                    )?;
                    Some(buffer)
                }
                _ => None,
            },
            _ => None,
        };
        let buffer = buffer
            .map(|buffer| {
                let format = parse_optional_context3d_enum(
                    activation,
                    args.get(3),
                    Context3DVertexBufferFormat::Float4,
                    "vertexStreamFormat",
                )?;
                Ok::<_, Error<'gc>>((buffer, format))
            })
            .transpose()?;
        let offset = args.get_i32(activation, 2)?;
        if let Some((buffer, format)) = &buffer {
            let format_size = match format {
                Context3DVertexBufferFormat::Float1 | Context3DVertexBufferFormat::Bytes4 => 1,
                Context3DVertexBufferFormat::Float2 => 2,
                Context3DVertexBufferFormat::Float3 => 3,
                Context3DVertexBufferFormat::Float4 => 4,
            };
            if offset < 0
                || (offset as u32).saturating_add(format_size) > buffer.data32_per_vertex() as u32
            {
                return Err(throw_error(
                    activation,
                    "Invalid Context3D vertex buffer offset",
                ));
            }
        }
        context3d.set_vertex_buffer_at(index as u32, buffer, offset.max(0) as u32);
    }
    Ok(Value::Undefined)
}

fn draw_triangles<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Context3D(context3d) = this.native() {
        check_context3d_not_disposed(activation, context3d)?;
        let Some(Value::Object(index_buffer)) = args.first().copied() else {
            return Ok(Value::Undefined);
        };
        let NativeObject::IndexBuffer3D(index_buffer) = index_buffer.native() else {
            return Ok(Value::Undefined);
        };
        check_resource_not_disposed(activation, index_buffer.is_disposed(), "IndexBuffer3D")?;
        let first_index = args.get_i32(activation, 1)?;
        let num_triangles = args
            .get_optional(2)
            .map(|value| value.coerce_to_i32(activation))
            .transpose()?
            .unwrap_or(-1);
        if first_index < 0 || num_triangles < -1 {
            return Err(throw_error(activation, "Invalid Context3D triangle range"));
        }
        if !context3d.with_context_3d(|ctx| ctx.should_render()) {
            return Err(throw_error(
                activation,
                "Context3D back buffer is not configured",
            ));
        }
        if !context3d.with_context_3d(|ctx| ctx.buffers_cleared()) {
            return Err(throw_error(
                activation,
                "All buffers need to be cleared every frame before drawing.",
            ));
        }
        if context3d.enable_error_checking()
            && !context3d.with_context_3d(|ctx| ctx.scissor_rectangle_is_valid())
        {
            return Err(throw_error(
                activation,
                "Scissor rectangle is set but does not intersect the framebuffer.",
            ));
        }
        let first_index = first_index as u32;
        let available_indices = index_buffer.count();
        let triangle_count = if num_triangles == -1 {
            available_indices.saturating_sub(first_index as usize) / 3
        } else {
            num_triangles as usize
        };
        if (first_index as usize).saturating_add(triangle_count.saturating_mul(3))
            > available_indices
        {
            return Err(throw_error(activation, "Invalid Context3D triangle range"));
        }
        if context3d.enable_error_checking()
            && context3d.with_context_3d(|ctx| ctx.missing_vertex_attribute_data())
        {
            return Err(throw_error(
                activation,
                "Stream is read by the current vertex program but is not set.",
            ));
        }
        context3d.draw_triangles(index_buffer, first_index, triangle_count as i32);
    }
    Ok(Value::Undefined)
}

fn set_culling<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Context3D(context3d) = this.native() {
        check_context3d_not_disposed(activation, context3d)?;
        let face: Context3DTriangleFace =
            parse_context3d_enum(activation, args.get(0), "triangleFaceToCull")?;
        context3d.set_culling(face);
    }
    Ok(Value::Undefined)
}

fn set_color_mask<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Context3D(context3d) = this.native() {
        check_context3d_not_disposed(activation, context3d)?;
        let red = args
            .get(0)
            .copied()
            .unwrap_or(Value::Undefined)
            .as_bool(activation.swf_version());
        let green = args
            .get(1)
            .copied()
            .unwrap_or(Value::Undefined)
            .as_bool(activation.swf_version());
        let blue = args
            .get(2)
            .copied()
            .unwrap_or(Value::Undefined)
            .as_bool(activation.swf_version());
        let alpha = args
            .get(3)
            .copied()
            .unwrap_or(Value::Undefined)
            .as_bool(activation.swf_version());
        context3d.set_color_mask(red, green, blue, alpha);
    }
    Ok(Value::Undefined)
}

fn set_depth_test<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Context3D(context3d) = this.native() {
        check_context3d_not_disposed(activation, context3d)?;
        let depth_mask = args
            .get(0)
            .copied()
            .unwrap_or(Value::Undefined)
            .as_bool(activation.swf_version());
        let mode: Context3DCompareMode =
            parse_context3d_enum(activation, args.get(1), "passCompareMode")?;
        context3d.set_depth_test(depth_mask, mode);
    }
    Ok(Value::Undefined)
}

fn set_blend_factors<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Context3D(context3d) = this.native() {
        check_context3d_not_disposed(activation, context3d)?;
        let source: Context3DBlendFactor =
            parse_context3d_enum(activation, args.get(0), "sourceFactor")?;
        let destination: Context3DBlendFactor =
            parse_context3d_enum(activation, args.get(1), "destinationFactor")?;
        context3d.set_blend_factors(source, destination);
    }
    Ok(Value::Undefined)
}

fn align<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let align = activation.context.stage.align();
    let mut s = WString::with_capacity(4, false);
    // Match string values returned by AS.
    // It's possible to have an oxymoronic "LTRB".
    // This acts the same as "TL" (top-left takes priority).
    // This order is different between AVM1 and AVM2!
    use crate::display_object::StageAlign;
    if align.contains(StageAlign::LEFT) {
        s.push_byte(b'L');
    }
    if align.contains(StageAlign::TOP) {
        s.push_byte(b'T');
    }
    if align.contains(StageAlign::RIGHT) {
        s.push_byte(b'R');
    }
    if align.contains(StageAlign::BOTTOM) {
        s.push_byte(b'B');
    }
    let align = AvmString::new(activation.gc(), s);
    Ok(align.into())
}

fn set_align<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let align = args
        .get(0)
        .unwrap_or(&Value::Undefined)
        .coerce_to_string(activation)?
        .parse()
        .unwrap_or_default();
    activation
        .context
        .stage
        .set_align(activation.context, align);
    Ok(Value::Undefined)
}

fn height<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(activation.context.stage.stage_size().1.into())
}

fn scale_mode<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let scale_mode = AvmString::new_utf8(
        activation.gc(),
        activation.context.stage.scale_mode().to_avm_string(),
    );
    Ok(scale_mode.into())
}

fn set_scale_mode<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let scale_mode = args
        .get(0)
        .unwrap_or(&Value::Undefined)
        .coerce_to_string(activation)?
        .parse()
        .unwrap_or_default();
    activation
        .context
        .stage
        .set_scale_mode(activation.context, scale_mode, true);
    Ok(Value::Undefined)
}

fn display_state<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let state = if activation.context.stage.is_fullscreen() {
        istr!("fullScreen")
    } else {
        istr!("normal")
    };

    Ok(state.into())
}

fn set_display_state<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let display_state = args
        .get(0)
        .unwrap_or(&Value::Undefined)
        .coerce_to_string(activation)?;

    if display_state.eq_ignore_case(WStr::from_units(b"fullscreen")) {
        activation
            .context
            .stage
            .set_display_state(activation.context, StageDisplayState::FullScreen);
    } else if display_state.eq_ignore_case(WStr::from_units(b"normal")) {
        activation
            .context
            .stage
            .set_display_state(activation.context, StageDisplayState::Normal);
    }

    Ok(Value::Undefined)
}

fn show_menu<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(activation.context.stage.show_menu().into())
}

fn set_show_menu<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let show_menu = args
        .get(0)
        .unwrap_or(&true.into())
        .to_owned()
        .as_bool(activation.swf_version());
    activation.context.stage.set_show_menu(show_menu);
    Ok(Value::Undefined)
}

fn width<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(activation.context.stage.stage_size().0.into())
}
