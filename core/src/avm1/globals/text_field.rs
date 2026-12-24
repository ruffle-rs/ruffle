use crate::avm1::activation::Activation;
use crate::avm1::error::Error;
use crate::avm1::globals::object::define_listeners;
use crate::avm1::globals::{bitmap_filter, text_format};
use crate::avm1::object::NativeObject;
use crate::avm1::property_decl::{
    self, DeclContext, PropertyOrder, StaticDeclarations, SystemClass,
};
use crate::avm1::{ArrayBuilder, Attribute, Object, Value, globals};
use crate::display_object::{
    AutoSizeMode, EditText, TDisplayObject, TInteractiveObject, TextSelection,
};
use crate::html::TextFormat;
use crate::string::{AvmString, WStr};
use gc_arena::Gc;
use ruffle_macros::istr;
use swf::Color;

macro_rules! tf_method {
    ($fn:expr) => {
        |activation, this, args| {
            if let Some(display_object) = this.as_display_object() {
                if let Some(text_field) = display_object.as_edit_text() {
                    return $fn(text_field, activation, args);
                }
            }
            Ok(Value::Undefined)
        }
    };
}

macro_rules! tf_getter {
    ($get:expr) => {
        |activation, this, _args| {
            if let Some(display_object) = this.as_display_object() {
                if let Some(edit_text) = display_object.as_edit_text() {
                    return $get(edit_text, activation);
                }
            }
            Ok(Value::Undefined)
        }
    };
}

macro_rules! tf_setter {
    ($set:expr) => {
        |activation, this, args| {
            if let Some(display_object) = this.as_display_object() {
                if let Some(edit_text) = display_object.as_edit_text() {
                    let value = args.get(0).unwrap_or(&Value::Undefined).clone();
                    $set(edit_text, activation, value)?;
                }
            }
            Ok(Value::Undefined)
        }
    };
}

const PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    "replaceSel" => method(tf_method!(replace_sel); DONT_ENUM | DONT_DELETE | VERSION_6);
    "getTextFormat" => method(tf_method!(get_text_format); DONT_ENUM | DONT_DELETE | VERSION_6);
    "setTextFormat" => method(tf_method!(set_text_format); DONT_ENUM | DONT_DELETE | VERSION_6);
    "removeTextField" => method(tf_method!(remove_text_field); DONT_ENUM | DONT_DELETE | VERSION_6);
    "getNewTextFormat" => method(tf_method!(get_new_text_format); DONT_ENUM | DONT_DELETE | VERSION_6);
    "setNewTextFormat" => method(tf_method!(set_new_text_format); DONT_ENUM | DONT_DELETE | VERSION_6);
    "getDepth" => method(globals::get_depth; DONT_ENUM | DONT_DELETE | READ_ONLY | VERSION_6);
    "replaceText" => method(tf_method!(replace_text); DONT_ENUM | DONT_DELETE | VERSION_7);
    "gridFitType" => property(tf_getter!(grid_fit_type), tf_setter!(set_grid_fit_type); VERSION_8);
    "antiAliasType" => property(tf_getter!(anti_alias_type), tf_setter!(set_anti_alias_type); VERSION_8);
    "thickness" => property(tf_getter!(thickness), tf_setter!(set_thickness); VERSION_8);
    "sharpness" => property(tf_getter!(sharpness), tf_setter!(set_sharpness); VERSION_8);
    "filters" => property(tf_getter!(filters), tf_setter!(set_filters); DONT_DELETE | VERSION_8);
};

/// Defined lazily by the constructor, see
/// [`property_decl::define_lazy_proto_properties`].
const LAZY_PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    "scroll" => property(tf_getter!(scroll), tf_setter!(set_scroll));
    "maxscroll" => property(tf_getter!(maxscroll));
    "borderColor" => property(tf_getter!(border_color), tf_setter!(set_border_color));
    "backgroundColor" => property(tf_getter!(background_color), tf_setter!(set_background_color));
    "textColor" => property(tf_getter!(text_color), tf_setter!(set_text_color));
    // NOTE: `tabEnabled` is not a built-in property of TextField.
    "tabIndex" => property(tf_getter!(tab_index), tf_setter!(set_tab_index));
    "autoSize" => property(tf_getter!(auto_size), tf_setter!(set_auto_size));
    "text" => property(tf_getter!(text), tf_setter!(set_text));
    "type" => property(tf_getter!(get_type), tf_setter!(set_type));
    "htmlText" => property(tf_getter!(html_text), tf_setter!(set_html_text));
    "variable" => property(tf_getter!(variable), tf_setter!(set_variable));
    "hscroll" => property(tf_getter!(hscroll), tf_setter!(set_hscroll));
    "maxhscroll" => property(tf_getter!(maxhscroll));
    "maxChars" => property(tf_getter!(max_chars), tf_setter!(set_max_chars));
    "embedFonts" => property(tf_getter!(embed_fonts), tf_setter!(set_embed_fonts));
    "html" => property(tf_getter!(html), tf_setter!(set_html));
    "border" => property(tf_getter!(border), tf_setter!(set_border));
    "background" => property(tf_getter!(background), tf_setter!(set_background));
    "wordWrap" => property(tf_getter!(word_wrap), tf_setter!(set_word_wrap));
    "password" => property(tf_getter!(password), tf_setter!(set_password));
    "multiline" => property(tf_getter!(multiline), tf_setter!(set_multiline));
    "selectable" => property(tf_getter!(selectable), tf_setter!(set_selectable));
    "length" => property(tf_getter!(length));
    "bottomScroll" => property(tf_getter!(bottom_scroll));
    "textWidth" => property(tf_getter!(text_width));
    "textHeight" => property(tf_getter!(text_height));
    "restrict" => property(tf_getter!(restrict), tf_setter!(set_restrict));
    "condenseWhite" => property(tf_getter!(condense_white), tf_setter!(set_condense_white));
    "mouseWheelEnabled" => property(tf_getter!(mouse_wheel_enabled), tf_setter!(set_mouse_wheel_enabled));
    "styleSheet" => property(tf_getter!(style_sheet), tf_setter!(set_style_sheet));
};

pub fn create_class<'gc>(
    context: &mut DeclContext<'_, 'gc>,
    super_proto: Object<'gc>,
) -> SystemClass<'gc> {
    let class = context.native_class(
        constructor,
        None,
        super_proto,
        PropertyOrder::PrototypeFirst,
    );
    context.define_properties_on(class.proto, PROTO_DECLS(context));
    class
}

/// The constructor, also called on the objects of TextField display objects.
/// Besides defining the lazily defined prototype properties, which happens
/// even for `new TextField()` without a display object, it gives the object
/// its own listeners.
fn constructor<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(Value::Object(proto)) = this.get_data(istr!("__proto__"), activation) {
        property_decl::define_lazy_proto_properties(activation, proto, LAZY_PROTO_DECLS);
    }

    // The object listens to itself, so its own handlers run before those of
    // other listeners.
    define_listeners(
        activation,
        this,
        [this.into()],
        Attribute::DONT_ENUM | Attribute::DONT_DELETE,
    );

    Ok(this.into())
}

pub fn password<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.is_password().into())
}

pub fn set_password<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    this.set_password(value.as_bool(activation.swf_version()), activation.context);
    Ok(())
}

fn new_text_format<'gc>(
    activation: &mut Activation<'_, 'gc>,
    text_format: TextFormat,
) -> Object<'gc> {
    // FIXME: this should return `undefined` when called on a `TextField` instantiated
    // with a custom class; see the `avm1/globals_monkeypatch` test.
    // Why? (and how exactly?)

    let proto = activation.resolve_prototype([istr!("TextFormat")]);
    let object = Object::new(&activation.context.strings, proto);
    object.set_native(
        activation.gc(),
        NativeObject::TextFormat(Gc::new(activation.gc(), text_format.into())),
    );
    text_format::define_instance_properties(activation, object);
    if let Some(Value::Object(proto)) = proto {
        text_format::define_lazy_proto_properties(activation, proto);
    }
    object
}

fn get_new_text_format<'gc>(
    text_field: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let text_format = text_field.new_text_format();
    Ok(new_text_format(activation, text_format).into())
}

fn set_new_text_format<'gc>(
    text_field: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(text_format) = args.get(0).and_then(|v| v.as_object_ignoring_clip())
        && let NativeObject::TextFormat(text_format) = text_format.native()
    {
        text_field.set_new_text_format(text_format.borrow().clone());
        // The next text or HTML text assignment applies even when the text doesn't change.
        text_field.force_next_text_update();
    }

    Ok(Value::Undefined)
}

fn get_text_format<'gc>(
    text_field: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let (begin_index, end_index) = match args {
        [begin_index, end_index, ..] => {
            let begin_index = begin_index.coerce_to_i32(activation)?;
            let end_index = end_index.coerce_to_i32(activation)?;
            (begin_index, end_index)
        }
        [begin_index] => {
            let begin_index = begin_index.coerce_to_i32(activation)?;
            (begin_index, begin_index.wrapping_add(1))
        }
        [] => (0, i32::MAX),
    };

    let text_length = text_field.text_length();
    let clamp = |index: i32| (index.max(0) as usize).min(text_length);
    let (begin_index, end_index) = (clamp(begin_index), clamp(end_index));

    // Empty ranges have no format.
    // TODO: Move this check to `EditText::text_format` once AVM2's
    // `getTextFormat` is verified to handle reversed ranges the same way.
    let text_format = if begin_index < end_index {
        text_field.text_format(begin_index, end_index)
    } else {
        TextFormat::default()
    };
    Ok(new_text_format(activation, text_format).into())
}

fn set_text_format<'gc>(
    text_field: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let mut error = None;
    let (begin_index, end_index, text_format) = match args {
        [begin_index, end_index, text_format, ..] => {
            let begin_index = begin_index.coerce_to_i32(activation)?.max(0) as usize;
            let end_index = end_index.coerce_to_i32(activation)?.max(0) as usize;
            (begin_index, end_index, text_format)
        }
        [begin_index, text_format, ..] => {
            // When coercing the index throws, Flash Player still applies
            // the format at index 0, and throws afterwards.
            let begin_index = begin_index.coerce_to_i32(activation).unwrap_or_else(|e| {
                error = Some(e);
                0
            });
            let end_index = begin_index.wrapping_add(1).max(0) as usize;
            (begin_index.max(0) as usize, end_index, text_format)
        }
        [text_format] => {
            let begin_index = 0;
            let end_index = text_field.text_length();
            (begin_index, end_index, text_format)
        }
        _ => return Ok(Value::Undefined),
    };

    if let Some(text_format) = text_format.as_object_ignoring_clip()
        && let NativeObject::TextFormat(text_format) = text_format.native()
    {
        text_field.set_text_format(
            begin_index,
            end_index,
            text_format.borrow().clone(),
            activation.context,
        );
    }

    error.map_or(Ok(Value::Undefined), Err)
}

fn replace_sel<'gc>(
    text_field: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let text = args
        .get(0)
        .unwrap_or(&Value::Undefined)
        .coerce_to_string(activation)?;

    // TODO: The AS2 reference says that this only works if you first call TextField.focus(),
    // but that doesn't seem to be the case; seems to default to inserting at the start of the text.
    // Verify the exact behavior.
    let selection = text_field
        .selection()
        .unwrap_or_else(|| TextSelection::for_position(0));
    text_field.replace_text(
        selection.start(),
        selection.end(),
        &text,
        activation.context,
    );
    text_field.set_selection(Some(TextSelection::for_position(
        selection.start() + text.len(),
    )));

    text_field.propagate_text_binding(activation);

    Ok(Value::Undefined)
}

fn replace_text<'gc>(
    text_field: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let from = args
        .get(0)
        .cloned()
        .unwrap_or(Value::Undefined)
        .coerce_to_f64(activation)?;
    let to = args
        .get(1)
        .cloned()
        .unwrap_or(Value::Undefined)
        .coerce_to_f64(activation)?;
    let text = args
        .get(2)
        .cloned()
        .unwrap_or(Value::Undefined)
        .coerce_to_string(activation)?;

    text_field.replace_text(from as usize, to as usize, &text, activation.context);

    Ok(Value::Undefined)
}

pub fn remove_text_field<'gc>(
    text_field: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    globals::remove_display_object(text_field.into(), activation);
    Ok(Value::Undefined)
}

pub fn text<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(AvmString::new(activation.gc(), this.text()).into())
}

pub fn set_text<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    this.set_text(&value.coerce_to_string(activation)?, activation.context);
    this.propagate_text_binding(activation);

    Ok(())
}

pub fn html<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.is_html().into())
}

pub fn set_html<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let value = value.as_bool(activation.swf_version());
    this.set_is_html(value);
    Ok(())
}

pub fn text_color<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(color) = this.new_text_format().color {
        return Ok(color.to_rgb().into());
    }
    Ok(Value::Undefined)
}

pub fn set_text_color<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let rgb = value.coerce_to_u32(activation)?;
    let text_format = TextFormat {
        color: Some(swf::Color::from_rgb(rgb, 0)),
        ..Default::default()
    };
    this.set_text_format(
        0,
        this.text_length(),
        text_format.clone(),
        activation.context,
    );
    this.set_new_text_format(text_format);
    Ok(())
}

pub fn html_text<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(AvmString::new(activation.gc(), this.html_text()).into())
}

pub fn set_html_text<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let text = value.coerce_to_string(activation)?;
    this.set_html_text(&text, activation.context);
    // Changing the htmlText does NOT update variable bindings (does not call EditText::propagate_text_binding).
    Ok(())
}

pub fn background<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.has_background().into())
}

pub fn set_background<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let has_background = value.as_bool(activation.swf_version());
    this.set_has_background(has_background);
    Ok(())
}

pub fn background_color<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.background_color().to_rgb().into())
}

pub fn set_background_color<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let rgb = value.coerce_to_u32(activation)?;
    let color = Color::from_rgb(rgb, 255);
    this.set_background_color(color);
    Ok(())
}

pub fn border<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.has_border().into())
}

pub fn set_border<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let has_border = value.as_bool(activation.swf_version());
    this.set_has_border(has_border);
    Ok(())
}

pub fn border_color<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.border_color().to_rgb().into())
}

pub fn set_border_color<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let rgb = value.coerce_to_u32(activation)?;
    let color = Color::from_rgb(rgb, 255);
    this.set_border_color(color);
    Ok(())
}

pub fn embed_fonts<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok((!this.is_device_font()).into())
}

pub fn set_embed_fonts<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let embed_fonts = value.as_bool(activation.swf_version());
    this.set_is_device_font(activation.context, !embed_fonts);
    Ok(())
}

pub fn length<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok((this.text_length() as f64).into())
}

pub fn text_width<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let metrics = this.measure_text(activation.context);
    Ok(metrics.0.trunc_to_pixel().to_pixels().into())
}

pub fn text_height<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let metrics = this.measure_text(activation.context);
    Ok(metrics.1.trunc_to_pixel().to_pixels().into())
}

pub fn mouse_wheel_enabled<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.is_mouse_wheel_enabled().into())
}

pub fn set_mouse_wheel_enabled<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let is_enabled = value.as_bool(activation.swf_version());
    this.set_mouse_wheel_enabled(is_enabled);
    Ok(())
}

pub fn multiline<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.is_multiline().into())
}

pub fn set_multiline<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let is_multiline = value.as_bool(activation.swf_version());
    this.set_multiline(is_multiline, activation.context);
    Ok(())
}

pub fn selectable<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.is_selectable().into())
}

pub fn set_selectable<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let set_selectable = value.as_bool(activation.swf_version());
    this.set_selectable(set_selectable);
    Ok(())
}

fn variable<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    // Unset `variable` returns null, not undefined
    Ok(this.variable().map(Value::from).unwrap_or(Value::Null))
}

fn set_variable<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let variable = match value {
        Value::Undefined | Value::Null => None,
        v => Some(v.coerce_to_string(activation)?),
    };
    this.set_variable(variable, activation);
    Ok(())
}

pub fn word_wrap<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.is_word_wrap().into())
}

pub fn set_word_wrap<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let is_word_wrap = value.as_bool(activation.swf_version());
    this.set_word_wrap(is_word_wrap, activation.context);
    Ok(())
}

pub fn auto_size<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let autosize = match this.autosize() {
        AutoSizeMode::None => istr!("none"),
        AutoSizeMode::Left => istr!("left"),
        AutoSizeMode::Center => istr!("center"),
        AutoSizeMode::Right => istr!("right"),
    };

    Ok(autosize.into())
}

pub fn set_auto_size<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let mode = if let Value::Bool(value) = value {
        if value {
            AutoSizeMode::Left
        } else {
            AutoSizeMode::None
        }
    } else {
        let mode = value.coerce_to_string(activation)?;
        if mode.eq_ignore_case(WStr::from_units(b"left")) {
            AutoSizeMode::Left
        } else if mode.eq_ignore_case(WStr::from_units(b"center")) {
            AutoSizeMode::Center
        } else if mode.eq_ignore_case(WStr::from_units(b"right")) {
            AutoSizeMode::Right
        } else {
            AutoSizeMode::None
        }
    };
    this.set_autosize(mode, activation.context);

    Ok(())
}

pub fn get_type<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let tf_type = match this.is_editable() {
        true => istr!("input"),
        false => istr!("dynamic"),
    };
    Ok(tf_type.into())
}

pub fn set_type<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let value = value.coerce_to_string(activation)?;

    if value.eq_ignore_case(WStr::from_units(b"input")) {
        this.set_editable(true);
    } else if value.eq_ignore_case(WStr::from_units(b"dynamic")) {
        this.set_editable(false)
    } else {
        tracing::warn!("Invalid TextField.type: {}", value);
    }

    Ok(())
}

pub fn hscroll<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.hscroll().into())
}

pub fn set_hscroll<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    // SWF v8 and earlier has the simple clamping behaviour below. SWF v9+ is much more complicated. See #4634.
    let hscroll_pixels = f64::from(value.coerce_to_i32(activation)?);
    let clamped = hscroll_pixels.clamp(0.0, this.maxhscroll());
    this.set_hscroll(clamped);
    Ok(())
}

pub fn maxhscroll<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.maxhscroll().into())
}

pub fn scroll<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(Value::from_usize_lossy(this.scroll()))
}

pub fn set_scroll<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let input = value.coerce_to_f64(activation)?;
    this.set_scroll(input, true, activation.context);
    Ok(())
}

pub fn maxscroll<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(Value::from_usize_lossy(this.maxscroll()))
}

pub fn set_max_chars<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let input = value.coerce_to_i32(activation)?;
    this.set_max_chars(input);
    Ok(())
}

pub fn max_chars<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let max = if this.max_chars() != 0 {
        this.max_chars().into()
    } else {
        Value::Null
    };
    Ok(max)
}

pub fn bottom_scroll<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(Value::from_usize_lossy(this.bottom_scroll()))
}

pub fn anti_alias_type<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if this.render_settings().is_advanced() {
        Ok(istr!("advanced").into())
    } else {
        Ok(istr!("normal").into())
    }
}

pub fn set_anti_alias_type<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let old_settings = this.render_settings();
    let new_type = value.coerce_to_string(activation)?;

    if &new_type == b"advanced" {
        this.set_render_settings(old_settings.with_advanced_rendering());
    } else if &new_type == b"normal" {
        this.set_render_settings(old_settings.with_normal_rendering());
    }

    Ok(())
}

pub fn grid_fit_type<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let grid_fit_type = match this.render_settings().grid_fit() {
        swf::TextGridFit::None => istr!("none"),
        swf::TextGridFit::Pixel => istr!("pixel"),
        swf::TextGridFit::SubPixel => istr!("subpixel"),
    };

    Ok(grid_fit_type.into())
}

pub fn set_grid_fit_type<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let old_settings = this.render_settings();
    let new_type = value.coerce_to_string(activation)?;

    if &new_type == b"pixel" {
        this.set_render_settings(old_settings.with_grid_fit(swf::TextGridFit::Pixel));
    } else if &new_type == b"subpixel" {
        this.set_render_settings(old_settings.with_grid_fit(swf::TextGridFit::SubPixel));
    } else if &new_type == b"none" {
        this.set_render_settings(old_settings.with_grid_fit(swf::TextGridFit::None));
    } // NOTE: In AS2 invalid values do nothing.

    Ok(())
}

pub fn thickness<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.render_settings().thickness().into())
}

pub fn set_thickness<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let old_settings = this.render_settings();
    let new_thickness = value.coerce_to_f64(activation)?;

    this.set_render_settings(old_settings.with_thickness(new_thickness as f32));

    Ok(())
}

pub fn sharpness<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.render_settings().sharpness().into())
}

pub fn set_sharpness<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let old_settings = this.render_settings();
    let new_sharpness = value.coerce_to_f64(activation)?;

    this.set_render_settings(old_settings.with_sharpness(new_sharpness as f32));

    Ok(())
}

fn filters<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(ArrayBuilder::new(activation)
        .with(
            this.filters()
                .iter()
                .map(|filter| bitmap_filter::filter_to_avm1(activation, filter.clone())),
        )
        .into())
}

fn set_filters<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let mut filters = vec![];
    if let Value::Object(value) = value {
        for index in value.get_keys(activation, false).into_iter().rev() {
            let filter_object = value
                .get(index, activation)?
                .coerce_to_object_or_bare(activation)?;
            if let Some(filter) = bitmap_filter::avm1_to_filter(filter_object, activation.context) {
                filters.push(filter);
            }
        }
    }
    this.set_filters(filters.into_boxed_slice());
    Ok(())
}

fn restrict<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    match this.restrict() {
        Some(value) => Ok(AvmString::new(activation.gc(), value).into()),
        None => Ok(Value::Null),
    }
}

fn set_restrict<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    match value {
        Value::Undefined | Value::Null => {
            this.set_restrict(None);
        }
        _ => {
            let text = value.coerce_to_string(activation)?;
            if text.is_empty() {
                // According to docs, an empty string means that you cannot enter any character,
                // but according to reality, an empty string is equivalent to null in AVM1.
                this.set_restrict(None);
            } else {
                this.set_restrict(Some(&text));
            }
        }
    };
    Ok(())
}

pub fn tab_index<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(index) = this.tab_index() {
        Ok(Value::Number(f64::from(index as u32)))
    } else {
        Ok(Value::Undefined)
    }
}

pub fn set_tab_index<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let value = match value {
        Value::Undefined | Value::Null => None,
        _ => {
            // `tabIndex` is u32 in TextField, compared to i32 in Button and MovieClip,
            // but that is only a data representation difference,
            // as both are interpreted as i32.
            let u32_value = value.coerce_to_u32(activation)?;
            Some(u32_value as i32)
        }
    };
    this.set_tab_index(value);
    Ok(())
}

pub fn condense_white<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(this.condense_white().into())
}

pub fn set_condense_white<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let condense_white = value.as_bool(activation.swf_version());
    this.set_condense_white(condense_white);
    Ok(())
}

pub fn style_sheet<'gc>(
    this: EditText<'gc>,
    _activation: &mut Activation<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(match this.style_sheet_avm1() {
        Some(style_sheet) => Value::Object(style_sheet),
        None => Value::Undefined,
    })
}

pub fn set_style_sheet<'gc>(
    this: EditText<'gc>,
    activation: &mut Activation<'_, 'gc>,
    value: Value<'gc>,
) -> Result<(), Error<'gc>> {
    let style_sheet = match value {
        Value::Object(object) => Some(object),
        _ => None,
    };
    this.set_style_sheet_avm1(activation.context, style_sheet);
    Ok(())
}
