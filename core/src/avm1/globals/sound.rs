//! AVM1 Sound object

use std::cell::Cell;
use std::fmt;
use std::io::Cursor;

use gc_arena::barrier::unlock;
use gc_arena::{Collect, Gc, Lock, Mutation};
use id3::Tag;
use ruffle_macros::istr;

use crate::avm1::activation::Activation;
use crate::avm1::clamp::Clamp;
use crate::avm1::error::Error;
use crate::avm1::function::FunctionObject;
use crate::avm1::property_decl::{DeclContext, PropertyOrder, StaticDeclarations, SystemClass};
use crate::avm1::{ArrayBuilder, Attribute, ExecutionReason, NativeObject, Object, Value};
use crate::backend::audio::{SoundHandle, SoundInstanceHandle};
use crate::backend::navigator::Request;
use crate::character::Character;
use crate::config::NetworkingAccessMode;
use crate::context::UpdateContext;
use crate::display_object::{DisplayObject, SoundTransform, TDisplayObject};
use crate::string::AvmString;
use crate::{avm_warn, avm1_stub};

/// Represents information about the Sound when `loadSound()` has been called.
#[derive(Clone, Copy, Collect)]
#[collect(no_drop)]
pub struct ExternalSound<'gc>(Gc<'gc, ExternalSoundData>);

#[derive(Collect)]
#[collect(no_drop)]
struct ExternalSoundData {
    /// Whether this sound is set to be streaming.
    /// This will be true if `Sound.loadSound` was called with `isStreaming` of `true`.
    /// A streaming sound can only have a single active instance.
    is_streaming: Cell<bool>,

    /// Whether this sound will autoplay
    will_autoplay: Cell<bool>,

    /// A dedicated sound transform for this sound.
    transform: Cell<SoundTransform>,

    /// Whether we are currently loading a sound.
    is_loading: Cell<bool>,

    /// The load generation associated with this external sound.
    /// Used to prevent multiple simultaneous loads on one Sound.
    load_id: Cell<u32>,
}

impl<'gc> ExternalSound<'gc> {
    pub fn empty(mc: &Mutation<'gc>, is_streaming: bool, load_id: u32) -> ExternalSound<'gc> {
        ExternalSound(Gc::new(
            mc,
            ExternalSoundData {
                is_streaming: Cell::new(is_streaming),
                will_autoplay: Cell::new(is_streaming),
                transform: Cell::new(SoundTransform::default()),
                is_loading: Cell::new(true),
                load_id: Cell::new(load_id),
            },
        ))
    }

    pub fn is_streaming(self) -> bool {
        self.0.is_streaming.get()
    }

    pub fn will_autoplay(self) -> bool {
        self.0.will_autoplay.get()
    }

    pub fn set_will_autoplay(self, will_autoplay: bool) {
        self.0.will_autoplay.set(will_autoplay);
    }

    pub fn transform(self) -> SoundTransform {
        self.0.transform.get()
    }

    pub fn set_transform(
        self,
        context: &mut UpdateContext<'gc>,
        sound: Option<SoundHandle>,
        sound_transform: SoundTransform,
    ) {
        self.0.transform.set(sound_transform);

        if let Some(sound) = sound {
            context.set_sound_transform_with_handle(sound, sound_transform);
        }
    }

    pub fn is_loading(self) -> bool {
        self.0.is_loading.get()
    }

    pub fn set_is_loading(self, is_loading: bool) {
        self.0.is_loading.set(is_loading)
    }

    pub fn load_id(self) -> u32 {
        self.0.load_id.get()
    }
}

/// A `Sound` object that is tied to a sound from the `AudioBackend`.
#[derive(Clone, Copy, Collect)]
#[collect(no_drop)]
pub struct Sound<'gc>(Gc<'gc, SoundData<'gc>>);

#[derive(Collect)]
#[collect(no_drop)]
struct SoundData<'gc> {
    /// The sound that is attached to this object.
    sound: Cell<Option<SoundHandle>>,

    /// The instance of the last played sound on this object.
    sound_instance: Cell<Option<SoundInstanceHandle>>,

    /// The target path for the display object that will "own" this sound.
    /// Whether this resolves to a valid display object or not at the time of calling it
    /// will affect the functionality of most methods; see `has_valid_owner`.
    target: Option<AvmString<'gc>>,

    /// Position of the last playing sound in milliseconds.
    position: Cell<u32>,

    /// Duration of the currently attached sound in milliseconds.
    duration: Cell<Option<u32>>,

    /// Data for playing external sounds on this object.
    /// This is `Some` when this sound has had `loadSound()` called on it,
    /// and therefore enters a state of being "separated" from its
    /// original owner (even if it was controlling global sound initially),
    /// and can then only ever control externally loaded sounds.
    external: Lock<Option<ExternalSound<'gc>>>,
}

impl fmt::Debug for Sound<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("Sound")
            .field("ptr", &Gc::as_ptr(self.0))
            .field("sound", &self.0.sound.get())
            .field("sound_instance", &self.0.sound_instance.get())
            .field("target", &self.0.target)
            .finish()
    }
}

impl<'gc> Sound<'gc> {
    pub fn empty(mc: &Mutation<'gc>, target: Option<AvmString<'gc>>) -> Sound<'gc> {
        Sound(Gc::new(
            mc,
            SoundData {
                sound: Cell::new(None),
                sound_instance: Cell::new(None),
                target,
                position: Cell::new(0),
                duration: Cell::new(None),
                external: Lock::new(None),
            },
        ))
    }

    pub fn duration(self) -> Option<u32> {
        self.0.duration.get()
    }

    pub fn set_duration(self, duration: Option<u32>) {
        self.0.duration.set(duration);
    }

    pub fn sound(self) -> Option<SoundHandle> {
        self.0.sound.get()
    }

    pub fn set_sound(
        self,
        activation: &mut Activation<'_, 'gc>,
        sound_object: Object<'gc>,
        sound: Option<SoundHandle>,
    ) {
        self.0.sound.set(sound);

        // `position` and `duration` are only defined when a sound is loaded.
        if !sound_object.has_property(activation, istr!("position"))
            || !sound_object.has_property(activation, istr!("duration"))
        {
            let fn_proto = activation.resolve_prototype([istr!("Function")]);
            let getter_position =
                FunctionObject::native(position).build(activation.strings(), fn_proto, None);
            let getter_duration =
                FunctionObject::native(duration).build(activation.strings(), fn_proto, None);

            sound_object.add_property(
                activation.gc(),
                istr!("position"),
                getter_position,
                None,
                Attribute::DONT_ENUM | Attribute::DONT_DELETE,
            );
            sound_object.add_property(
                activation.gc(),
                istr!("duration"),
                getter_duration,
                None,
                Attribute::DONT_ENUM | Attribute::DONT_DELETE,
            );
        }
    }

    pub fn sound_instance(self) -> Option<SoundInstanceHandle> {
        self.0.sound_instance.get()
    }

    pub fn set_sound_instance(self, sound_instance: Option<SoundInstanceHandle>) {
        self.0.sound_instance.set(sound_instance);
    }

    /// Tries to resolve the display object at the `target` path and returns it.
    ///
    /// Note that this will also return `None` if this object is set to
    /// play external audio, even if the target display object exists.
    pub fn owner(self, activation: &mut Activation<'_, 'gc>) -> Option<DisplayObject<'gc>> {
        if let Some(target) = self.0.target
            && !self.is_external()
        {
            let start_clip = activation.target_clip_or_root();
            activation
                .resolve_target_display_object(start_clip, Value::String(target), false)
                .ok()?
        } else {
            None
        }
    }

    pub fn use_global_sound(self) -> bool {
        self.0.target.is_none()
    }

    /// Returns `true` if any one of the following is true:
    /// - We are controlling global sound.
    /// - We are playing an external MP3 sound.
    /// - The `target` *currently* resolves to a valid display object.
    pub fn has_valid_owner(self, activation: &mut Activation<'_, 'gc>) -> bool {
        self.use_global_sound() || self.is_external() || self.owner(activation).is_some()
    }

    /// Gets the sound transform for this sound. It goes through the following in order:
    /// 1. If we have our own sound transform (from `loadSound()` being called), return that.
    /// 2. If not, then if we are controlling global sound, return the global sound transform.
    /// 3. If not, then return the sound transform of our `owner`, if we have one.
    /// 4. If not, then return `None`.
    pub fn sound_transform(self, activation: &mut Activation<'_, 'gc>) -> Option<SoundTransform> {
        // `external` must be checked first since it takes precedence over every other case
        if let Some(external) = self.external() {
            Some(external.transform())
        } else if self.use_global_sound() {
            Some(*activation.context.global_sound_transform())
        } else if let Some(owner) = self.owner(activation) {
            Some(owner.base().sound_transform())
        } else {
            None
        }
    }

    pub fn position(self) -> u32 {
        self.0.position.get()
    }

    pub fn set_position(self, position: u32) {
        self.0.position.set(position);
    }

    pub fn external(self) -> Option<ExternalSound<'gc>> {
        self.0.external.get()
    }

    pub fn set_external(self, mc: &Mutation<'gc>, external_sound: ExternalSound<'gc>) {
        let write = Gc::write(mc, self.0);
        unlock!(write, SoundData, external).set(Some(external_sound));
    }

    /// Whether this Sound is set to play external audio
    /// (`loadSound()` has been called on it).
    pub fn is_external(self) -> bool {
        self.external().is_some()
    }

    pub fn load_id3(
        self,
        activation: &mut Activation<'_, 'gc>,
        sound_object: Object<'gc>,
        bytes: &[u8],
    ) -> Result<(), Error<'gc>> {
        let tag = Tag::read_from2(Cursor::new(bytes));
        let Ok(ref tag) = tag else {
            // no ID3, or malformed
            return Ok(());
        };

        let id3 = Object::new_without_proto(activation.gc());

        for frame in tag.frames() {
            let id_2_0 = frame.id();
            let id_2_0_avm = AvmString::new_utf8(activation.gc(), id_2_0);
            let id_1_0 = match id_2_0 {
                "COMM" => Some(istr!("comment")),
                "TALB" => Some(istr!("album")),
                "TCON" => Some(istr!("genre")),
                "TIT2" => Some(istr!("songname")),
                "TPE1" => Some(istr!("artist")),
                "TRCK" => Some(istr!("track")),
                "TYER" => Some(istr!("year")),
                _ => None,
            };

            let (value_1_0, value_2_0): (Value<'gc>, Value<'gc>) = match frame.content() {
                id3::Content::Text(text) => {
                    let value = AvmString::new_utf8(activation.gc(), text).into();
                    (value, value)
                }
                id3::Content::Comment(comment) => {
                    let value = AvmString::new_utf8(activation.gc(), &comment.text).into();

                    let comment_array =
                        if let Value::Object(comment_array) = id3.get(id_2_0_avm, activation)? {
                            comment_array
                        } else {
                            ArrayBuilder::empty(activation)
                        };

                    let len = comment_array.length(activation)?;
                    comment_array.set_element(activation, len, value)?;
                    comment_array.set_length(activation, len + 1)?;

                    // ID3 1.0 value is always the last comment.
                    // ID3 2.0 value aggregates all comments into an array.
                    (value, comment_array.into())
                }
                _ => continue,
            };

            if let Some(id_1_0) = id_1_0 {
                id3.set(id_1_0, value_1_0, activation)?;
            }

            // TODO: This probably should be set for FP 7+ only
            id3.set(id_2_0_avm, value_2_0, activation)?;
        }

        if !sound_object.has_property(activation, istr!("id3")) {
            sound_object.set(istr!("id3"), id3, activation)?;
            sound_object.set_attributes(
                activation.gc(),
                Some(istr!("id3")),
                Attribute::DONT_ENUM | Attribute::DONT_DELETE | Attribute::READ_ONLY,
                Attribute::empty(),
            );
        }

        let _ = sound_object.call_method(
            istr!("onID3"),
            // Flash always passes true as the first argument, even if docs say
            // the function does not accept anything. Can it be false?
            &[true.into()],
            activation,
            ExecutionReason::Special,
        );
        Ok(())
    }
}

const PROTO_DECLS: StaticDeclarations = declare_static_properties! {
    // Note: id3 is not a built-in property. See [`Sound::load_id3`].
    // Note: duration is defined later. See [`Sound::set_sound`].
    // Note: position is defined later. See [`Sound::set_sound`].
    "getPan" => method(get_pan; DONT_ENUM | DONT_DELETE | READ_ONLY);
    "getTransform" => method(get_transform; DONT_ENUM | DONT_DELETE | READ_ONLY);
    "getVolume" => method(get_volume; DONT_ENUM | DONT_DELETE | READ_ONLY);
    "setPan" => method(set_pan; DONT_ENUM | DONT_DELETE | READ_ONLY);
    "setTransform" => method(set_transform; DONT_ENUM | DONT_DELETE | READ_ONLY);
    "setVolume" => method(set_volume; DONT_ENUM | DONT_DELETE | READ_ONLY);
    "stop" => method(stop; DONT_ENUM | DONT_DELETE | READ_ONLY);
    "attachSound" => method(attach_sound; DONT_ENUM | DONT_DELETE | READ_ONLY);
    "start" => method(start; DONT_ENUM | DONT_DELETE | READ_ONLY);
    "getDuration" => method(duration; DONT_ENUM | DONT_DELETE | READ_ONLY | VERSION_6);
    "setDuration" => method(set_duration; DONT_ENUM | DONT_DELETE | READ_ONLY | VERSION_6);
    "getPosition" => method(position; DONT_ENUM | DONT_DELETE | READ_ONLY | VERSION_6);
    "setPosition" => method(set_position; DONT_ENUM | DONT_DELETE | READ_ONLY | VERSION_6);
    "loadSound" => method(load_sound; DONT_ENUM | DONT_DELETE | READ_ONLY | VERSION_6);
    "getBytesLoaded" => method(get_bytes_loaded; DONT_ENUM | DONT_DELETE | READ_ONLY | VERSION_6);
    "getBytesTotal" => method(get_bytes_total; DONT_ENUM | DONT_DELETE | READ_ONLY | VERSION_6);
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

/// Implements `Sound`
fn constructor<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    // 1st parameter is the display object that "owns" all sounds started by this object.
    // If `null` or `undefined` is provided, then the sound will be set to always
    // control the global sound. Otherwise, it gets coerced to a string path and will
    // try to be resolved every time a method needs it.
    // `Sound.setTransform`, `Sound.stop`, etc. will affect all sounds owned by the target clip.

    let target = args
        .get(0)
        // Null or Undefined means that we will use global sound
        .filter(|v| !matches!(v, Value::Null | Value::Undefined))
        .map(|value| value.coerce_to_string(activation))
        .transpose()?;

    let sound = Sound::empty(activation.gc(), target);
    this.set_native(activation.gc(), NativeObject::Sound(sound));

    Ok(this.into())
}

fn attach_sound<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Sound(sound) = this.native() {
        let name = args
            .get(0)
            .unwrap_or(&Value::Undefined)
            .coerce_to_string(activation)?;

        // A Sound that has had `loadSound()` called on it
        // can never again have sound characters attached to it.
        // This check works because `owner` always returns `None`
        // when `is_external()` is true.
        let movie = if sound.use_global_sound() && !sound.is_external() {
            activation.base_clip().avm1_root().movie()
        } else if let Some(owner) = sound.owner(activation) {
            owner.movie()
        } else {
            return Ok(Value::Undefined);
        };

        if let Some((_, Character::Sound(sound_handle))) = activation
            .context
            .library
            .library_for_movie_mut(movie)
            .character_by_export_name(&name)
        {
            sound.set_sound(activation, this, Some(sound_handle));
            sound.set_duration(
                activation
                    .context
                    .audio
                    .get_sound_duration(sound_handle)
                    .map(|d| d.as_millis().round() as u32),
            );
            sound.set_position(0);
        } else {
            avm_warn!(activation, "Sound.attachSound: Sound '{}' not found", name);
        }
    } else {
        avm_warn!(activation, "Sound.attachSound: this is not a Sound");
    }
    Ok(Value::Undefined)
}

fn duration<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    // TODO: Sound.duration was only added in SWFv6, but it is not version gated.
    // Return undefined for player <6 if we ever add player version emulation.
    if let NativeObject::Sound(sound) = this.native() {
        if sound.has_valid_owner(activation) {
            return Ok(sound.duration().map_or(Value::Undefined, Into::into));
        }
    } else {
        avm_warn!(activation, "Sound.duration: this is not a Sound");
    }
    Ok(Value::Undefined)
}

fn set_duration<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(Value::Undefined)
}

fn get_bytes_loaded<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "Sound", "getBytesLoaded");
    Ok(1.into())
}

fn get_bytes_total<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    avm1_stub!(activation, "Sound", "getBytesTotal");
    Ok(1.into())
}

fn get_pan<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Sound(sound) = this.native()
        && let Some(transform) = sound.sound_transform(activation)
    {
        Ok(transform.pan().into())
    } else {
        Ok(Value::Undefined)
    }
}

fn get_transform<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Sound(sound) = this.native()
        && let Some(transform) = sound.sound_transform(activation)
    {
        let obj = Object::new(
            &activation.context.strings,
            Some(activation.prototypes().object),
        );
        // Surprisingly `lr` means "right-to-left" and `rl` means "left-to-right".
        obj.set(istr!("ll"), transform.left_to_left, activation)?;
        obj.set(istr!("lr"), transform.right_to_left, activation)?;
        obj.set(istr!("rr"), transform.right_to_right, activation)?;
        obj.set(istr!("rl"), transform.left_to_right, activation)?;
        Ok(obj.into())
    } else {
        Ok(Value::Undefined)
    }
}

fn get_volume<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Sound(sound) = this.native()
        && let Some(transform) = sound.sound_transform(activation)
    {
        Ok(transform.volume.into())
    } else {
        Ok(Value::Undefined)
    }
}

fn load_sound<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Sound(sound) = this.native()
        && sound.has_valid_owner(activation)
        && let Some(url) = args.get(0)
        && activation.context.allow_networking != NetworkingAccessMode::None
    {
        let url = url.coerce_to_string(activation)?;
        let is_streaming = args
            .get(1)
            .unwrap_or(&Value::Undefined)
            .as_bool(activation.swf_version());

        let mut load_id = 0;

        if let Some(external) = sound.external() {
            // Any external sound instances that are playing
            // are stopped when `loadSound` is called again, streaming or not.
            // (Previous `attachSound` instances will continue to play.)
            if let Some(sound) = sound.sound() {
                activation.context.stop_sounds_with_handle(sound);
            }

            // If a load on this Sound is already in progress,
            // onLoad gets called with success as `false`.
            if external.is_loading() {
                let _ = this.call_method(
                    istr!("onLoad"),
                    &[false.into()],
                    activation,
                    ExecutionReason::Special,
                );
            }

            // Add 1 to the load counter for this Sound
            load_id = external.load_id() + 1;
        }

        sound.set_external(
            activation.gc(),
            ExternalSound::empty(activation.gc(), is_streaming, load_id),
        );

        let request_url = url.to_utf8_lossy().into_owned();

        // Local files are loaded synchronously on the FP desktop projector;
        // that is, execution is paused until the load has completed.
        // TODO: This check should probably be implemented into `NavigatorBackend`.
        #[cfg(not(target_family = "wasm"))]
        {
            let is_blocking = activation
                .context
                .navigator
                .resolve_url(&request_url)
                .is_ok_and(|resolved| resolved.scheme() == "file");

            if is_blocking {
                let _ = crate::loader::load_sound_avm1_blocking(
                    activation.context,
                    this,
                    Request::get(request_url),
                    load_id,
                );
                return Ok(Value::Undefined);
            }
        }

        let future = crate::loader::load_sound_avm1(
            activation.context,
            this,
            Request::get(request_url),
            load_id,
        );
        activation.context.navigator.spawn_future(future);
    }
    Ok(Value::Undefined)
}

fn position<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    // TODO: Sound.position was only added in SWFv6, but it is not version gated.
    // Return undefined for player <6 if we ever add player version emulation.
    if let NativeObject::Sound(sound) = this.native() {
        if sound.sound().is_some() && sound.has_valid_owner(activation) {
            return Ok(sound.position().into());
        }
    } else {
        avm_warn!(activation, "Sound.position: this is not a Sound");
    }
    Ok(Value::Undefined)
}

fn set_pan<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Sound(sound) = this.native() {
        let pan = args
            .get(0)
            .unwrap_or(&0.into())
            .coerce_to_f64(activation)?
            .clamp_to_i32();
        if let Some(external) = sound.external() {
            external.set_transform(
                activation.context,
                sound.sound(),
                external.transform().with_pan(pan),
            );
        } else if let Some(owner) = sound.owner(activation) {
            let transform = owner.base().sound_transform();
            owner.set_sound_transform(activation.context, transform.with_pan(pan));
        } else if sound.use_global_sound() {
            let transform = activation.context.global_sound_transform();
            activation
                .context
                .set_global_sound_transform(transform.with_pan(pan));
        }
    }

    Ok(Value::Undefined)
}

fn set_transform<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Sound(sound) = this.native() {
        let obj = args
            .get(0)
            .unwrap_or(&Value::Undefined)
            .coerce_to_object_or_bare(activation)?;

        let owner = sound.owner(activation);

        if owner.is_none() && !sound.use_global_sound() && !sound.is_external() {
            return Ok(Value::Undefined);
        }

        // Check first if we have our own sound transform.
        // If we don't, then see if we currently have a valid owner.
        // If not, then use the global sound transform.
        let mut transform = sound
            .external()
            .map(ExternalSound::transform)
            .unwrap_or_else(|| {
                owner.map_or_else(
                    || *activation.context.global_sound_transform(),
                    |owner| owner.base().sound_transform(),
                )
            });

        if obj.has_own_property(activation, istr!("ll")) {
            transform.left_to_left = obj
                .get(istr!("ll"), activation)?
                .coerce_to_i32(activation)?;
        }
        // Surprisingly `lr` means "right-to-left" and `rl` means "left-to-right".
        if obj.has_own_property(activation, istr!("rl")) {
            transform.left_to_right = obj
                .get(istr!("rl"), activation)?
                .coerce_to_i32(activation)?;
        }
        if obj.has_own_property(activation, istr!("lr")) {
            transform.right_to_left = obj
                .get(istr!("lr"), activation)?
                .coerce_to_i32(activation)?;
        }
        if obj.has_own_property(activation, istr!("rr")) {
            transform.right_to_right = obj
                .get(istr!("rr"), activation)?
                .coerce_to_i32(activation)?;
        }

        if let Some(external) = sound.external() {
            external.set_transform(activation.context, sound.sound(), transform);
        } else if let Some(owner) = owner {
            owner.set_sound_transform(activation.context, transform);
        } else {
            activation.context.set_global_sound_transform(transform);
        };
    }
    Ok(Value::Undefined)
}

fn set_volume<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Sound(sound) = this.native() {
        let volume = args
            .get(0)
            .unwrap_or(&0.into())
            .coerce_to_f64(activation)?
            .clamp_to_i32();
        if let Some(external) = sound.external() {
            let transform = SoundTransform {
                volume,
                ..external.transform()
            };
            external.set_transform(activation.context, sound.sound(), transform);
        } else if let Some(owner) = sound.owner(activation) {
            let transform = SoundTransform {
                volume,
                ..owner.base().sound_transform()
            };
            owner.set_sound_transform(activation.context, transform);
        } else if sound.use_global_sound() {
            let transform = SoundTransform {
                volume,
                ..*activation.context.global_sound_transform()
            };
            activation.context.set_global_sound_transform(transform);
        }
    }

    Ok(Value::Undefined)
}

pub fn start<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Sound(sound) = this.native() {
        if sound.has_valid_owner(activation) {
            let is_streaming = sound.external().is_some_and(ExternalSound::is_streaming);

            let start_offset = args.get(0).unwrap_or(&0.into()).coerce_to_f64(activation)?;
            let loops = args
                .get(1)
                // Loops are ignored if the sound is streaming, per the docs.
                .filter(|_| !is_streaming)
                .unwrap_or(&1.into())
                .coerce_to_f64(activation)?;

            // TODO: Handle loops > u16::MAX.
            let loops = (loops as u16).max(1);
            if let Some(sound_handle) = sound.sound() {
                if is_streaming {
                    // Streaming MP3s can only have a single active instance.
                    if let Some(sound_instance) = sound.sound_instance() {
                        activation.context.stop_sound(sound_instance);
                    }
                }
                let owner = sound.owner(activation);
                let sound_instance = activation.context.start_sound(
                    sound_handle,
                    &swf::SoundInfo {
                        event: swf::SoundEvent::Start,
                        in_sample: if start_offset > 0.0 {
                            Some((start_offset * 44100.0) as u32)
                        } else {
                            None
                        },
                        out_sample: None,
                        num_loops: loops,
                        envelope: None,
                    },
                    sound.external().map(ExternalSound::transform),
                    owner,
                    Some(this),
                );
                if sound_instance.is_some() {
                    sound.set_sound_instance(sound_instance);
                }
            } else {
                avm_warn!(activation, "Sound.start: No sound is attached");
            }
        }
    } else {
        avm_warn!(activation, "Sound.start: Invalid sound");
    }

    Ok(Value::Undefined)
}

fn stop<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Object<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    if let NativeObject::Sound(sound) = this.native() {
        if let Some(external) = sound.external() {
            external.set_will_autoplay(false);
        }
        if let Some(name) = args.get(0) {
            // Usage 1: Stop all instances of a particular sound, using the name parameter.
            // If this parameter is given, but we're playing external sound, then do nothing.
            let name = name.coerce_to_string(activation)?;

            let movie = if sound.use_global_sound() && !sound.is_external() {
                activation.base_clip().avm1_root().movie()
            } else if let Some(owner) = sound.owner(activation) {
                owner.movie()
            } else {
                return Ok(Value::Undefined);
            };

            if let Some((_, Character::Sound(sound))) = activation
                .context
                .library
                .library_for_movie_mut(movie)
                .character_by_export_name(&name)
            {
                // FIXME: This isn't entirely correct. We should only
                // stop sounds with this name on this particular sound object;
                // right now we're stopping *all* sound objects playing this sound.
                activation.context.stop_sounds_with_handle(sound);
            } else {
                avm_warn!(activation, "Sound.stop: Sound '{}' not found", name);
            }
        } else if sound.is_external() {
            // Usage 2: If there is no name and we're playing external sound,
            // then stop any instances of that sound.
            if let Some(sound) = sound.sound() {
                activation.context.stop_sounds_with_handle(sound);
            }
            sound.set_sound_instance(None);
        } else if let Some(owner) = sound.owner(activation) {
            // Usage 3: If there is no name and we have an owner,
            // then stop all sound running within a given clip.
            activation.context.stop_sounds_with_display_object(owner);
            sound.set_sound_instance(None);
        } else if sound.use_global_sound() {
            // Usage 4: If there is no name and we are linked to global sound,
            // this call acts like `stopAllSounds()`.
            activation.context.stop_all_sounds();
        }
    } else {
        avm_warn!(activation, "Sound.stop: this is not a Sound");
    }

    Ok(Value::Undefined)
}

fn set_position<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    _this: Object<'gc>,
    _args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(Value::Undefined)
}
