//! Object trait to expose objects to AVM

use crate::avm1::function::{ExecutionName, ExecutionReason, FunctionObject};
use crate::avm1::globals::bevel_filter::BevelFilter;
use crate::avm1::globals::blur_filter::BlurFilter;
use crate::avm1::globals::color_matrix_filter::ColorMatrixFilter;
use crate::avm1::globals::color_transform::ColorTransformObject;
use crate::avm1::globals::convolution_filter::ConvolutionFilter;
use crate::avm1::globals::date::Date;
use crate::avm1::globals::displacement_map_filter::DisplacementMapFilter;
use crate::avm1::globals::drop_shadow_filter::DropShadowFilter;
use crate::avm1::globals::file_reference::FileReferenceObject;
use crate::avm1::globals::glow_filter::GlowFilter;
use crate::avm1::globals::gradient_filter::GradientFilter;
use crate::avm1::globals::local_connection::LocalConnection;
use crate::avm1::globals::netconnection::NetConnection;
use crate::avm1::globals::shared_object::SharedObject;
use crate::avm1::globals::sound::Sound;
use crate::avm1::globals::style_sheet::StyleSheetObject;
use crate::avm1::globals::text_snapshot::TextSnapshotObject;
use crate::avm1::globals::transform::TransformObject;
use crate::avm1::globals::xml::Xml;
use crate::avm1::globals::xml_socket::XmlSocket;
use crate::avm1::object::super_object::SuperObject;
use crate::avm1::xml::XmlNode;
use crate::avm1::{Activation, Error, Value};
use crate::bitmap::bitmap_data::BitmapData;
use crate::display_object::{
    Avm1Button, DisplayObject, EditText, MovieClip, TDisplayObject as _, Video,
};
use crate::html::TextFormat;
use crate::streams::NetStream;
use crate::string::{AvmString, WStr};
use gc_arena::{Collect, Gc, Mutation};
use ruffle_macros::istr;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;

mod script_object;
pub mod stage_object;
pub mod super_object;

pub use script_object::{Object, ObjectHandle, ObjectWeak};

/// Parse a canonical nonnegative AVM1 array index.
pub(crate) fn parse_canonical_array_index(name: &WStr) -> Option<i32> {
    let Ok(index) = name.parse::<i32>() else {
        return None;
    };

    // A canonical nonnegative decimal index has no sign or leading zero.
    let is_canonical = match index {
        0 => name.len() == 1,
        1.. => name
            .get(0)
            .is_some_and(|first| (b'1' as u16..=b'9' as u16).contains(&first)),
        _ => false,
    };

    debug_assert_eq!(
        is_canonical,
        index >= 0 && name == index.to_string().as_bytes()
    );

    is_canonical.then_some(index)
}

#[derive(Copy, Clone, Collect)]
#[collect(no_drop)]
pub enum NativeObject<'gc> {
    None,

    /// A `super` object, used to call superclass methods.
    ///
    /// `super` objects should never have any properties (including `__proto__`); instead,
    /// relevant operations are forwarded to the `SuperObject`'s target.
    Super(SuperObject<'gc>),
    /// A boxed boolean.
    Bool(bool),
    /// A boxed number.
    Number(BoxedF64<'gc>),
    /// A boxed string.
    String(AvmString<'gc>),
    /// Marker indicating that this object should behave like an array.
    ///
    /// This stores no data; all array properties are stored on the object's main `PropertyMap`.
    /// TODO(moulins): that doesn't seem entirely correct; in Flash Player, it is possible in
    /// certain circumstances (e.g. in a subclass constructor, before calling `super()`) to
    /// 'desynchronize' the "property view" and the "array view" (used by, e.g., `toString()`).
    Array(()),
    Function(Gc<'gc, FunctionObject<'gc>>),

    MovieClip(MovieClip<'gc>),
    /// A MovieClip whose script object is no longer a valid cached reference target.
    InvalidMovieClipReferenceTarget(MovieClip<'gc>),
    Button(Avm1Button<'gc>),
    EditText(EditText<'gc>),
    Video(Video<'gc>),

    Date(Gc<'gc, Cell<Date>>),
    BlurFilter(BlurFilter<'gc>),
    BevelFilter(BevelFilter<'gc>),
    GlowFilter(GlowFilter<'gc>),
    DropShadowFilter(DropShadowFilter<'gc>),
    ColorMatrixFilter(ColorMatrixFilter<'gc>),
    DisplacementMapFilter(DisplacementMapFilter<'gc>),
    ConvolutionFilter(ConvolutionFilter<'gc>),
    GradientBevelFilter(GradientFilter<'gc>),
    GradientGlowFilter(GradientFilter<'gc>),
    ColorTransform(Gc<'gc, ColorTransformObject>),
    Transform(TransformObject<'gc>),
    TextFormat(Gc<'gc, RefCell<TextFormat>>),
    NetStream(NetStream<'gc>),
    BitmapData(BitmapData<'gc>),
    Xml(Xml<'gc>),
    XmlNode(XmlNode<'gc>),
    SharedObject(Gc<'gc, RefCell<SharedObject>>),
    XmlSocket(XmlSocket<'gc>),
    FileReference(FileReferenceObject<'gc>),
    NetConnection(NetConnection<'gc>),
    LocalConnection(LocalConnection<'gc>),
    Sound(Sound<'gc>),
    StyleSheet(StyleSheetObject<'gc>),
    TextSnapshot(TextSnapshotObject<'gc>),
}

const _: () = assert!(size_of::<NativeObject<'_>>() <= size_of::<[usize; 2]>());

/// Small wrapper struct to keep boxed f64s word-sized on every architecture.
#[derive(Copy, Clone, Collect)]
#[collect(no_drop)]
pub struct BoxedF64<'gc> {
    #[cfg(target_pointer_width = "64")]
    value: f64,
    #[cfg(not(target_pointer_width = "64"))]
    value: Gc<'gc, f64>,
    _marker: PhantomData<Gc<'gc, ()>>,
}

impl<'gc> BoxedF64<'gc> {
    #[inline]
    pub fn new(#[allow(unused)] mc: &Mutation<'gc>, value: f64) -> Self {
        Self {
            #[cfg(target_pointer_width = "64")]
            value,
            #[cfg(not(target_pointer_width = "64"))]
            value: Gc::new(mc, value),
            _marker: PhantomData,
        }
    }

    #[inline]
    pub fn value(self) -> f64 {
        #[cfg(target_pointer_width = "64")]
        return self.value;
        #[cfg(not(target_pointer_width = "64"))]
        return *self.value;
    }
}

impl<'gc> NativeObject<'gc> {
    pub fn as_display_object(self) -> Option<DisplayObject<'gc>> {
        match self {
            Self::MovieClip(dobj) | Self::InvalidMovieClipReferenceTarget(dobj) => {
                Some(DisplayObject::MovieClip(dobj))
            }
            Self::Button(dobj) => Some(DisplayObject::Avm1Button(dobj)),
            Self::EditText(dobj) => Some(DisplayObject::EditText(dobj)),
            Self::Video(dobj) => Some(DisplayObject::Video(dobj)),
            _ => None,
        }
    }
}

impl<'gc> Object<'gc> {
    /// Retrieve a named property from the object, or its prototype.
    /// Returns `None` if the property couldn't be found.
    pub fn get_opt(
        self,
        name: impl Into<AvmString<'gc>>,
        activation: &mut Activation<'_, 'gc>,
        call_resolve_fn: bool,
    ) -> Result<Option<Value<'gc>>, Error<'gc>> {
        // This duplicates logic already present in `SuperObject::proto` and so doesn't seem necessary.
        // But removing it would make `SuperObject`s go through an extra iteration in `search_prototype`,
        // which impacts the maximum possible depth before `Error::PrototypeRecursionLimit`.
        // TODO(moulins): Test this limit and figure out what is correct.
        let (this, proto) = if let Some(super_object) = self.as_super_object() {
            (super_object.this(), super_object.proto(activation))
        } else {
            (self, Value::Object(self))
        };

        let result = search_prototype(proto, name.into(), activation, this, call_resolve_fn)?;
        Ok(result.map(|(value, _depth)| value))
    }

    /// Retrieve a named property from the object, or its prototype.
    /// If the property couldn't be found, try to find and call a `__resolve` handler.
    pub fn get(
        self,
        name: impl Into<AvmString<'gc>>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        self.get_opt(name, activation, true)
            .map(|v| v.unwrap_or(Value::Undefined))
    }

    /// Retrieve a non-virtual property from the object, or its prototype.
    pub fn get_stored(
        self,
        name: AvmString<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        let mut depth = 0;
        let mut proto = Value::Object(self);

        while let Value::Object(p) = proto {
            if depth == 255 {
                return Err(Error::PrototypeRecursionLimit);
            }

            if let Some(value) = p.get_local_stored(name, activation) {
                return Ok(value);
            }

            proto = p.proto(activation);
            depth += 1;
        }

        Ok(Value::Undefined)
    }

    /// Set a named property on this object, or its prototype.
    #[inline]
    pub fn set(
        self,
        name: impl Into<AvmString<'gc>>,
        value: impl Into<Value<'gc>>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<(), Error<'gc>> {
        self.set_internal(name.into(), value.into(), activation)
    }

    /// Non-generic body of `set`, kept separate to avoid duplicating this large
    /// function across every monomorphization of the outer wrapper.
    #[inline(never)]
    fn set_internal(
        self,
        name: AvmString<'gc>,
        mut value: Value<'gc>,
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<(), Error<'gc>> {
        if name.is_empty() {
            return Ok(());
        }

        let (this, mut proto) = if let Some(super_object) = self.as_super_object() {
            (super_object.this(), super_object.proto(activation))
        } else {
            (self, Value::Object(self))
        };
        let watcher_result = self.call_watcher(activation, name, &mut value, this);

        if !self.has_own_property(activation, name) {
            // Before actually inserting a new property, we need to crawl the
            // prototype chain for virtual setters.
            while let Value::Object(this_proto) = proto {
                if this_proto.has_own_virtual(activation, name) {
                    let result = this_proto.call_setter(name, this.into(), value, activation);
                    match result {
                        Ok(_) => {}
                        Err(Error::PropertyRecursionLimit) => {
                            // Flash ignores it for compatibility with SWF<7.
                        }
                        Err(e) => {
                            return Err(e);
                        }
                    }
                    return Ok(());
                }

                proto = this_proto.proto(activation);
            }
        }

        let result = self.set_local(name, value, activation, this);
        watcher_result.and(result)
    }

    /// Call a method on the object.
    ///
    /// It is highly recommended to use this convenience method to perform
    /// method calls. It is morally equivalent to an AVM1 `ActionCallMethod`
    /// opcode. It will take care of retrieving the method, calculating its
    /// base prototype for `super` calls, and providing it with the correct
    /// `this` parameter.
    pub fn call_method(
        self,
        name: AvmString<'gc>,
        args: &[Value<'gc>],
        activation: &mut Activation<'_, 'gc>,
        reason: ExecutionReason,
    ) -> Result<Value<'gc>, Error<'gc>> {
        self.call_method_inner(name, args, activation, reason, false)
    }

    pub(crate) fn call_method_for_unload(
        self,
        name: AvmString<'gc>,
        args: &[Value<'gc>],
        activation: &mut Activation<'_, 'gc>,
    ) -> Result<Value<'gc>, Error<'gc>> {
        self.call_method_inner(name, args, activation, ExecutionReason::Special, true)
    }

    fn call_method_inner(
        self,
        name: AvmString<'gc>,
        args: &[Value<'gc>],
        activation: &mut Activation<'_, 'gc>,
        reason: ExecutionReason,
        allow_removed: bool,
    ) -> Result<Value<'gc>, Error<'gc>> {
        // Cached MovieClip references keep their original script object alive,
        // but method calls after unloadMovie target the clip's current script object.
        if !allow_removed
            && let NativeObject::InvalidMovieClipReferenceTarget(movie_clip) =
                self.native_no_super()
            && !activation.is_unload_target(DisplayObject::MovieClip(movie_clip))
            && let Some(current_object) = movie_clip.object1()
            && current_object.is_valid_movie_clip_reference_target()
        {
            return current_object.call_method_inner(name, args, activation, reason, allow_removed);
        }

        match self.native_no_super() {
            NativeObject::Super(zuper) => {
                return zuper.call_method(name, args, activation, reason);
            }
            native => {
                if !allow_removed
                    && native.as_display_object().is_some_and(|dobj| {
                        dobj.avm1_removed() && !activation.is_unload_target(dobj)
                    })
                {
                    return Ok(Value::Undefined);
                }
            }
        }

        // 'special' method calls appear to skip the `__resolve` fallback logic
        let call_resolve_fn = !matches!(reason, ExecutionReason::Special);
        let Some((Value::Object(method), depth)) =
            search_prototype(Value::Object(self), name, activation, self, call_resolve_fn)?
        else {
            return Ok(Value::Undefined);
        };

        // If the method was found on the object itself, change `depth` as-if
        // the method was found on the object's prototype.
        let depth = depth.max(1);

        match method.as_function() {
            Some(exec) => exec.exec(
                ExecutionName::Dynamic(name),
                activation,
                self.into(),
                depth,
                args,
                reason,
                method,
            ),
            None => method.call(name, activation, self.into(), args),
        }
    }

    /// Determine if this object is an instance of a class.
    ///
    /// The class is provided in the form of its constructor function and the
    /// explicit prototype of that constructor function. It is assumed that
    /// they are already linked.
    ///
    /// Because ActionScript 2.0 added interfaces, this function cannot simply
    /// check the prototype chain and call it a day: each step in the chain has
    /// its own attached 'interface tree' which also needs to be checked.
    pub fn is_instance_of(
        self,
        activation: &mut Activation<'_, 'gc>,
        prototype: Object<'gc>,
    ) -> Result<bool, Error<'gc>> {
        // TODO(moulins): should we guard against infinite loops here?
        // A recursive prototype and/or interface chain will hang Flash Player.

        let mut interface_stack = smallvec::SmallVec::<[_; 4]>::new();
        let mut this = self;

        while let Value::Object(this_proto) = this.proto(activation) {
            interface_stack.push(this_proto);

            while let Some(interface) = interface_stack.pop() {
                if Object::ptr_eq(interface, prototype) {
                    return Ok(true);
                }

                interface_stack.extend(interface.interfaces().iter().cloned());
            }

            this = this_proto;
        }

        Ok(false)
    }

    /// Get the underlying XML node for this object, if it exists.
    pub fn as_xml_node(self) -> Option<XmlNode<'gc>> {
        match self.native() {
            NativeObject::Xml(xml) => Some(xml.root()),
            NativeObject::XmlNode(xml_node) => Some(xml_node),
            _ => None,
        }
    }

    /// Check if this object is in the prototype chain of the specified test object.
    pub fn is_prototype_of(self, activation: &mut Activation<'_, 'gc>, other: Object<'gc>) -> bool {
        // TODO(moulins): should we guard against infinite loops here?
        // A recursive prototype chain will hang Flash Player.

        let mut proto = other.proto(activation);

        while let Value::Object(proto_ob) = proto {
            if std::ptr::eq(self.as_ptr(), proto_ob.as_ptr()) {
                return true;
            }

            proto = proto_ob.proto(activation);
        }

        false
    }

    pub fn ptr_eq(a: Object<'gc>, b: Object<'gc>) -> bool {
        std::ptr::eq(a.as_ptr(), b.as_ptr())
    }

    pub fn get_stored_property(
        self,
        activation: &mut Activation<'_, 'gc>,
        name: AvmString<'gc>,
    ) -> Option<Value<'gc>> {
        let mut current_obj = Some(self);
        while let Some(obj) = current_obj {
            if obj.has_own_property(activation, name) {
                if obj.has_own_virtual(activation, name) {
                    // Ignore getters/setters
                    return None;
                }
                return obj.get_local_stored(name, activation);
            }
            current_obj = match obj.proto(activation) {
                Value::Object(o) => Some(o),
                _ => None,
            };
        }
        None
    }
}

pub enum ObjectPtr {}

/// Perform a prototype lookup of a given object.
///
/// This function returns both the `Value` and the prototype depth from which
/// it was grabbed from. If the property did not resolve, then it returns
/// `Ok(None)`.
///
/// The prototype depth can and should be used to populate the `depth`
/// parameter necessary to make `super` work.
pub fn search_prototype<'gc>(
    mut proto: Value<'gc>,
    name: AvmString<'gc>,
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    call_resolve_fn: bool,
) -> Result<Option<(Value<'gc>, u8)>, Error<'gc>> {
    let mut depth = 0;
    let orig_proto = proto;

    while let Value::Object(p) = proto {
        if depth == 255 {
            return Err(Error::PrototypeRecursionLimit);
        }

        if let Some(result) = p.call_getter(name, this.into(), activation).transpose() {
            match result {
                Err(Error::PropertyRecursionLimit) => {
                    // Flash falls back to local resolution for compatibility
                    // with SWF<7.
                }
                // TODO Should we propagate all errors here?
                Err(e @ Error::ThrownValue(_)) => return Err(e),
                Err(e @ Error::FunctionRecursionLimit(_)) => return Err(e),
                _ => {
                    let value = result.unwrap_or(Value::Undefined);
                    return Ok(Some((value, depth)));
                }
            };
        }

        if let Some(value) = p.get_local_stored(name, activation) {
            return Ok(Some((value, depth)));
        }

        proto = p.proto(activation);
        depth += 1;
    }

    if call_resolve_fn && let Some(resolve) = find_resolve_method(orig_proto, activation)? {
        let result = resolve.call(istr!("__resolve"), activation, this.into(), &[name.into()])?;
        return Ok(Some((result, 0)));
    }

    Ok(None)
}

/// Finds the appropriate `__resolve` method for an object, searching its hierarchy too.
pub fn find_resolve_method<'gc>(
    mut proto: Value<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<Option<Object<'gc>>, Error<'gc>> {
    let mut depth = 0;

    while let Value::Object(p) = proto {
        if depth == 255 {
            return Err(Error::PrototypeRecursionLimit);
        }

        let resolve = p.get_local_stored(istr!("__resolve"), activation);
        // FP completely skips over primitives (but not over non-function objects).
        if let Some(Value::Object(value)) = resolve {
            return Ok(Some(value));
        }

        proto = p.proto(activation);
        depth += 1;
    }

    Ok(None)
}
