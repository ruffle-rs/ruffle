//! Contexts and helper types passed between functions.

use crate::PlayerMode;
use crate::avm_rng::AvmRng;
use crate::avm1::Attribute;
use crate::avm1::Avm1;
use crate::avm1::MovieClipReference;
use crate::avm1::{Object as Avm1Object, Value as Avm1Value};
use crate::avm2::Activation as Avm2Activation;
use crate::avm2::api_version::ApiVersion;
use crate::avm2::{Avm2, LoaderInfoObject, SharedObjectObject, SoundChannelObject};
use crate::backend::{
    audio::{AudioBackend, AudioManager, SoundHandle, SoundInstanceHandle},
    locale::LocaleBackend,
    log::LogBackend,
    navigator::NavigatorBackend,
    storage::StorageBackend,
    ui::UiBackend,
};
use crate::config::NetworkingAccessMode;
use crate::context_menu::ContextMenuState;
use crate::display_object::{
    DisplayObject, EditText, MovieClip, SoundTransform, Stage, TDisplayObject,
    TDisplayObjectContainer,
};
use crate::events::PlayerNotification;
use crate::external::ExternalInterface;
use crate::focus_tracker::FocusTracker;
use crate::frame_lifecycle::FramePhase;
use crate::input::InputManager;
use crate::library::Library;
use crate::loader::LoadManager;
use crate::local_connection::LocalConnections;
use crate::net_connection::NetConnections;
use crate::orphan_manager::OrphanManager;
use crate::player::PostFrameCallback;
use crate::player::{EmulatedPlatform, MouseData, Player, PlayerRuntime};
use crate::socket::Sockets;
use crate::streams::StreamManager;
use crate::string::HasStringContext;
use crate::string::{AvmString, StringContext};
use crate::stub::StubCollection;
use crate::system_properties::SystemProperties;
use crate::tag_utils::{SwfMovie, SwfMovieData, SwfSlice};
use crate::timer::Timers;
use crate::vminterface::Instantiator;
use async_channel::Sender;
use core::fmt;
use enum_map::Enum;
use enum_map::EnumMap;
use gc_arena::{Collect, Mutation};
use ruffle_common::player_version::PlayerVersion;
use ruffle_render::backend::{BitmapCacheEntry, RenderBackend};
use ruffle_render::commands::{CommandHandler, CommandList};
use ruffle_render::matrix::Matrix;
use ruffle_render::transform::TransformStack;
use ruffle_video::backend::VideoBackend;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use swf::{Color, Point, Rectangle, Twips};
use web_time::Instant;

/// `UpdateContext` holds shared data that is used by the various subsystems of Ruffle.
/// `Player` creates this when it begins a tick and passes it through the call stack to
/// children and the VM.
pub struct UpdateContext<'gc> {
    /// The mutation context to allocate and mutate `Gc` pointers.
    ///
    /// NOTE: This is redundant with `strings.gc()`, but is used by
    /// too much code to remove.
    pub gc_context: &'gc Mutation<'gc>,

    /// The string context.
    pub strings: StringContext<'gc>,

    /// The queue of actions that will be run after the display list updates.
    /// Display objects and actions can push actions onto the queue.
    pub action_queue: &'gc mut ActionQueue<'gc>,

    /// A collection of stubs encountered during this movie.
    pub stub_tracker: &'gc mut StubCollection,

    /// The library containing character definitions for this SWF.
    /// Used to instantiate a `DisplayObject` of a given ID.
    pub library: &'gc mut Library<'gc>,

    /// The version of the Flash Player we are emulating.
    pub player_version: PlayerVersion,

    pub player_mode: PlayerMode,

    /// The platform of the Flash Player whose behavior we're matching.
    pub platform: EmulatedPlatform,

    /// The value of the `allowNetworking` parameter.
    pub allow_networking: NetworkingAccessMode,

    /// Requests that the player re-renders after this execution (e.g. due to `updateAfterEvent`).
    pub needs_render: &'gc mut bool,

    /// The root SWF file.
    pub root_swf: &'gc mut SwfMovie<'gc>,

    /// The audio backend, used by display objects and AVM to play audio.
    pub audio: &'gc mut dyn AudioBackend,

    /// The audio manager, managing all actively playing sounds.
    pub audio_manager: &'gc mut AudioManager<'gc>,

    /// The navigator backend, used by the AVM to make HTTP requests and visit webpages.
    pub navigator: &'gc mut dyn NavigatorBackend,

    /// The renderer, used by the display objects to draw themselves.
    pub renderer: &'gc mut dyn RenderBackend,

    /// The UI backend, used to detect user interactions.
    pub ui: &'gc mut dyn UiBackend,

    /// The storage backend, used for storing persistent state
    pub storage: &'gc mut dyn StorageBackend,

    /// The logging backend, used for trace output capturing.
    ///
    /// **DO NOT** use this field directly, use the `avm_trace` method instead.
    pub log: &'gc mut dyn LogBackend,

    /// The video backend, used for video decoding
    pub video: &'gc mut dyn VideoBackend,

    /// The locale backend.
    pub locale: &'gc mut dyn LocaleBackend,

    /// The RNG, used by the AVM `RandomNumber` opcode, `Math.random(),` and `random()`.
    pub rng: &'gc mut AvmRng,

    /// The current player's stage (including all loaded levels)
    pub stage: Stage<'gc>,

    pub mouse_data: &'gc mut MouseData<'gc>,

    /// The input manager, tracking keys state.
    pub input: &'gc InputManager,

    /// The location of the mouse when it was last over the player.
    pub mouse_position: &'gc Point<Twips>,

    /// The object being dragged via a `startDrag` action.
    pub drag_object: &'gc mut Option<crate::player::DragObject<'gc>>,

    /// Weak reference to the player.
    ///
    /// Recipients of an update context may upgrade the reference to ensure
    /// that the player lives across I/O boundaries.
    pub player: Weak<Mutex<Player>>,

    /// The player's load manager.
    ///
    /// This is required for asynchronous behavior, such as fetching data from
    /// a URL.
    pub load_manager: &'gc mut LoadManager<'gc>,

    /// The system properties
    pub system: &'gc mut SystemProperties,

    pub page_url: &'gc mut Option<String>,

    /// The current instance ID. Used to generate default `instanceN` names.
    pub instance_counter: &'gc mut i32,

    /// Shared objects cache
    pub avm1_shared_objects: &'gc mut HashMap<String, Avm1Object<'gc>>,

    /// Shared objects cache
    pub avm2_shared_objects: &'gc mut HashMap<String, SharedObjectObject<'gc>>,

    /// Text fields with unbound variable bindings.
    pub unbound_text_fields: &'gc mut Vec<EditText<'gc>>,

    /// Timed callbacks created with `setInterval`/`setTimeout`.
    pub timers: &'gc mut Timers<'gc>,

    pub current_context_menu: &'gc mut Option<ContextMenuState<'gc>>,

    /// The AVM1 global state.
    pub avm1: &'gc mut Avm1<'gc>,

    /// The AVM2 global state.
    pub avm2: &'gc mut Avm2<'gc>,

    /// External interface for (for example) JavaScript <-> ActionScript interaction
    pub external_interface: &'gc mut ExternalInterface<'gc>,

    /// The instant at which the current update started.
    pub update_start: Instant,

    /// The maximum amount of time that can be called before a `Error::ExecutionTimeout`
    /// is raised. This defaults to 15 seconds but can be changed.
    pub max_execution_duration: Duration,

    /// A tracker for the current keyboard focused element
    pub focus_tracker: FocusTracker<'gc>,

    /// How many times getTimer() was called so far. Used to detect busy-loops.
    pub times_get_time_called: u32,

    /// This frame's current fake time offset, used to pretend passage of time in time functions
    pub time_offset: &'gc mut u32,

    /// The current stage frame rate.
    pub frame_rate: &'gc mut f64,

    /// Whether movies are prevented from changing the stage frame rate.
    pub forced_frame_rate: bool,

    /// Amount of actions performed since the last timeout check
    pub actions_since_timeout_check: &'gc mut u32,

    /// The current frame processing phase.
    ///
    /// If we are not doing frame processing, then this is `FramePhase::Enter`.
    pub frame_phase: &'gc mut FramePhase,

    /// Manager of in-progress media streams.
    pub stream_manager: &'gc mut StreamManager<'gc>,

    pub sockets: &'gc mut Sockets<'gc>,

    /// List of active NetConnection instances.
    pub net_connections: &'gc mut NetConnections<'gc>,

    pub local_connections: &'gc mut LocalConnections<'gc>,

    pub orphan_manager: &'gc mut OrphanManager<'gc>,

    /// Dynamic root for allowing handles to GC objects to exist outside of the GC.
    pub dynamic_root: gc_arena::DynamicRootSet<'gc>,

    /// These functions are run at the end of each frame execution.
    /// Currently, this is just used for handling `Loader.loadBytes`
    pub post_frame_callbacks: &'gc mut Vec<PostFrameCallback<'gc>>,

    pub notification_sender: Option<&'gc Sender<PlayerNotification>>,

    // Movie clips whose frame scripts were registered during frame script phase
    // requires a separate clean-up pass when running frame-scripts instead of executing them in place
    pub frame_script_cleanup_queue: VecDeque<MovieClip<'gc>>,
}

impl<'gc> HasStringContext<'gc> for UpdateContext<'gc> {
    #[inline(always)]
    fn strings_ref(&self) -> &StringContext<'gc> {
        &self.strings
    }
}

/// Convenience methods for controlling audio.
impl<'gc> UpdateContext<'gc> {
    pub fn global_sound_transform(&self) -> &SoundTransform {
        self.audio_manager.global_sound_transform()
    }

    pub fn set_global_sound_transform(&mut self, sound_transform: SoundTransform) {
        self.audio_manager
            .set_global_sound_transform(sound_transform);
    }

    /// Get the local sound transform of a single sound instance.
    pub fn local_sound_transform(&self, instance: SoundInstanceHandle) -> Option<&SoundTransform> {
        self.audio_manager.local_sound_transform(instance)
    }

    /// Set the local sound transform of a single sound instance.
    pub fn set_local_sound_transform(
        &mut self,
        instance: SoundInstanceHandle,
        sound_transform: SoundTransform,
    ) {
        self.audio_manager
            .set_local_sound_transform(instance, sound_transform);
    }

    /// Set the local sound transform for each instance in a handle.
    pub fn set_sound_transform_with_handle(
        &mut self,
        sound: SoundHandle,
        sound_transform: SoundTransform,
    ) {
        self.audio_manager
            .set_sound_transform_with_handle(sound, sound_transform);
    }

    pub fn start_sound(
        &mut self,
        sound: SoundHandle,
        settings: &swf::SoundInfo,
        transform: Option<SoundTransform>,
        owner: Option<DisplayObject<'gc>>,
        avm1_object: Option<Avm1Object<'gc>>,
    ) -> Option<SoundInstanceHandle> {
        self.audio_manager
            .start_sound(self.audio, sound, settings, transform, owner, avm1_object)
    }

    pub fn attach_avm2_sound_channel(
        &mut self,
        instance: SoundInstanceHandle,
        avm2_object: SoundChannelObject<'gc>,
    ) {
        self.audio_manager
            .attach_avm2_sound_channel(instance, avm2_object);
    }

    pub fn stop_sound(&mut self, instance: SoundInstanceHandle) {
        self.audio_manager.stop_sound(self.audio, instance)
    }

    pub fn stop_sounds_with_handle(&mut self, sound: SoundHandle) {
        self.audio_manager
            .stop_sounds_with_handle(self.audio, sound)
    }

    pub fn stop_sounds_with_display_object(&mut self, display_object: DisplayObject<'gc>) {
        self.audio_manager
            .stop_sounds_with_display_object(self.audio, display_object)
    }

    pub fn stop_sounds_on_parent_and_children(&mut self, display_object: DisplayObject<'gc>) {
        self.audio_manager
            .stop_sounds_on_parent_and_children(self.audio, display_object)
    }

    pub fn stop_all_sounds(&mut self) {
        self.audio_manager.stop_all_sounds(self.audio)
    }

    pub fn is_sound_playing(&self, sound: SoundInstanceHandle) -> bool {
        self.audio_manager.is_sound_playing(sound)
    }

    pub fn is_sound_playing_with_handle(&self, sound: SoundHandle) -> bool {
        self.audio_manager.is_sound_playing_with_handle(sound)
    }

    pub fn start_stream(
        &mut self,
        movie_clip: MovieClip<'gc>,
        frame: u16,
        data: SwfSlice,
        stream_info: &swf::SoundStreamHead,
    ) -> Option<SoundInstanceHandle> {
        self.audio_manager
            .start_stream(self.audio, movie_clip, frame, data, stream_info)
    }

    pub fn set_sound_transforms_dirty(&mut self) {
        self.audio_manager.set_sound_transforms_dirty()
    }

    /// Change the root movie.
    ///
    /// This should only be called once, as it makes no attempt at proper clean-up
    /// of previous stage contents. If you need to load a new root movie, you
    /// should use `replace_root_movie`.
    pub fn set_root_movie(&mut self, movie: SwfMovieData) {
        if !self.forced_frame_rate {
            *self.frame_rate = movie.frame_rate().into();
        }

        tracing::info!(
            "Loaded SWF version {}, resolution {}x{} @ {} FPS",
            movie.version(),
            movie.width(),
            movie.height(),
            self.frame_rate,
        );

        self.system
            .initial_swf_version
            .get_or_insert(movie.version());

        *self.root_swf = SwfMovie::new(self.gc(), movie);
        *self.instance_counter = 0;

        if self.root_swf.is_action_script_3() {
            self.avm2.root_api_version =
                ApiVersion::from_swf_version(self.root_swf.version(), self.avm2.player_runtime);
        }

        self.stage.set_movie_size(
            self.root_swf.width().to_pixels() as u32,
            self.root_swf.height().to_pixels() as u32,
        );
        self.stage.set_movie(self.gc(), *self.root_swf);

        let stage_domain = self.avm2.stage_domain();
        let mut activation = Avm2Activation::from_domain(self, stage_domain);

        activation
            .context
            .library
            .library_for_movie_mut(*activation.context.root_swf)
            .set_avm2_domain(stage_domain);
        activation.context.ui.set_mouse_visible(true);

        let swf = *activation.context.root_swf;
        let root: DisplayObject = MovieClip::player_root_movie(&mut activation, swf).into();

        // The Stage `LoaderInfo` is permanently in the 'not yet loaded' state,
        // and has no associated `Loader` instance.
        // However, some properties are always accessible, and take their values
        // from the root SWF.
        let stage_loader_info =
            LoaderInfoObject::not_yet_loaded(&mut activation, swf, None, Some(root), true)
                .expect("Failed to construct Stage LoaderInfo");
        stage_loader_info.set_expose_content();

        activation
            .context
            .stage
            .set_loader_info(activation.gc(), stage_loader_info);

        root.set_depth(0);
        root.set_perspective_projection(None); // Set default PerspectiveProjection

        root.post_instantiation(self, None, Instantiator::Movie, false);
        root.set_default_root_name(self);

        // Set flashvars and the version parameters (AVM1 only)
        if let Some(flashvars) = root.object1() {
            for (key, value) in self.root_swf.parameters().iter() {
                flashvars.define_value(
                    self.gc(),
                    AvmString::new_utf8(self.gc(), key),
                    AvmString::new_utf8(self.gc(), value).into(),
                    Attribute::empty(),
                );
            }

            let version_string = self.system.get_version_string(self.player_version);
            flashvars.define_value(
                self.gc(),
                AvmString::new_ascii_static(self.gc(), b"$version"),
                AvmString::new_utf8(self.gc(), version_string).into(),
                Attribute::empty(),
            );
        }

        self.stage.replace_at_depth(self, root, 0);
        self.stage.build_matrices(self);
        self.audio.set_frame_rate(*self.frame_rate);
    }

    pub fn replace_root_movie(&mut self, movie: SwfMovieData) {
        // FIXME Use RAII here, e.g. destroy and recreate
        //       the player instance instead of cleaning up.

        // Clean up the stage before loading another root movie.
        self.sockets.close_all();
        self.timers.remove_all();

        self.set_root_movie(movie);
    }

    pub fn send_notification(&self, notification: PlayerNotification) {
        if let Some(notification_sender) = self.notification_sender
            && let Err(e) = notification_sender.try_send(notification)
        {
            tracing::error!("Failed to send player notification: {e}");
        }
    }
}

impl<'gc> UpdateContext<'gc> {
    /// Convenience method to retrieve the current GC context. Note that explicitly writing
    /// `self.gc_context` can be sometimes necessary to satisfy the borrow checker.
    #[inline(always)]
    pub fn gc(&self) -> &'gc Mutation<'gc> {
        self.gc_context
    }

    pub fn avm_trace(&self, message: &str) {
        self.log.avm_trace(&message.replace('\r', "\n"));
    }

    pub fn avm_warning(&self, message: &str) {
        self.log.avm_warning(message);
    }

    /// Obtain a strong reference to the current `Player`.
    pub fn player_handle(&self) -> Arc<Mutex<Player>> {
        self.player
            .upgrade()
            .expect("Could not upgrade weak reference to player")
    }
}

/// A queued ActionScript call.
#[derive(Collect)]
#[collect(no_drop)]
pub struct QueuedAction<'gc> {
    /// The movie clip this ActionScript is running on.
    pub clip: DisplayObject<'gc>,

    /// The type of action this is, along with the corresponding bytecode/method data.
    pub action_type: ActionType<'gc>,

    /// Whether this is an unload action, which can still run if the clip is removed.
    pub is_unload: bool,

    /// Whether this unload action was queued by delayed display-list removal.
    pub is_delayed_removal: bool,
}

/// Priority bucket for queued actions, grouped by which `ActionType`s land in
/// them. Variants are declared in execution order; [`ActionQueue::pop_action`]
/// drains the first-declared bucket first.
#[derive(Copy, Clone, Collect, Enum)]
#[collect(require_static)]
pub enum ActionPriority {
    /// AVM1 `initialize` clip events. Run first.
    Initialize,
    /// Unload callbacks that must run before first-frame construction.
    BeforeFirstFrameUnload,
    /// `MovieClip` construction actions.
    Construct,
    /// Normal frame/event actions, method calls and listener notifications.
    Default,
    /// Deferred unloadMovie operations. Run after all other queued actions.
    Unload,
}

/// Action and gotos need to be queued up to execute at the end of the frame.
#[derive(Collect)]
#[collect(no_drop)]
pub struct ActionQueue<'gc> {
    /// Each priority is kept in a separate bucket.
    action_queue: EnumMap<ActionPriority, VecDeque<QueuedAction<'gc>>>,

    /// Whether the frame-end action queue is currently being drained.
    frame_end_actions_running: bool,

    /// Nesting depth of AVM1 timeline actions currently being executed.
    frame_action_depth: u16,
}

impl<'gc> ActionQueue<'gc> {
    const DEFAULT_CAPACITY: usize = 32;

    /// Crates a new `ActionQueue` with an empty queue.
    pub fn new() -> Self {
        Self {
            action_queue: EnumMap::from_fn(|_| VecDeque::with_capacity(Self::DEFAULT_CAPACITY)),
            frame_end_actions_running: false,
            frame_action_depth: 0,
        }
    }

    pub(crate) fn set_frame_end_actions_running(&mut self, running: bool) {
        self.frame_end_actions_running = running;
    }

    pub(crate) fn is_frame_end_actions_running(&self) -> bool {
        self.frame_end_actions_running
    }

    pub(crate) fn begin_frame_action(&mut self) {
        self.frame_action_depth = self
            .frame_action_depth
            .checked_add(1)
            .expect("AVM1 frame action nesting overflow");
    }

    pub(crate) fn end_frame_action(&mut self) {
        self.frame_action_depth -= 1;
    }

    pub(crate) fn is_frame_action_running(&self) -> bool {
        self.frame_action_depth > 0
    }

    /// Queues an action to run for the given movie clip.
    /// The action will be skipped if the clip is removed before the action runs.
    pub fn queue_action(
        &mut self,
        clip: DisplayObject<'gc>,
        action_type: ActionType<'gc>,
        is_unload: bool,
    ) {
        self.queue_action_inner(clip, action_type, is_unload, false, None);
    }

    /// Queues an unload callback that must run before first-frame construction.
    pub fn queue_action_before_first_frame_unload(
        &mut self,
        clip: DisplayObject<'gc>,
        action_type: ActionType<'gc>,
    ) {
        self.queue_action_inner(
            clip,
            action_type,
            true,
            false,
            Some(ActionPriority::BeforeFirstFrameUnload),
        );
    }

    /// Queues an unload action generated by AVM1 delayed display-list removal.
    pub fn queue_delayed_removal_action(
        &mut self,
        clip: DisplayObject<'gc>,
        action_type: ActionType<'gc>,
    ) {
        self.queue_action_inner(clip, action_type, true, true, None);
    }

    fn queue_action_inner(
        &mut self,
        clip: DisplayObject<'gc>,
        action_type: ActionType<'gc>,
        is_unload: bool,
        is_delayed_removal: bool,
        priority_override: Option<ActionPriority>,
    ) {
        let priority = priority_override.unwrap_or_else(|| action_type.priority());
        let queue = &mut self.action_queue[priority];

        // Insert delayed-removal unload callbacks ahead of ordinary unload
        // callbacks in the trailing contiguous run of unload actions.
        // Do not move them across any non-unload action.
        let insertion_index = if is_delayed_removal && is_unload {
            let run_start = queue
                .iter()
                .rposition(|action| !action.is_unload)
                .map_or(0, |index| index + 1);

            queue
                .iter()
                .skip(run_start)
                .position(|action| !action.is_delayed_removal)
                .map_or(queue.len(), |offset| run_start + offset)
        } else {
            queue.len()
        };

        queue.insert(
            insertion_index,
            QueuedAction {
                clip,
                action_type,
                is_unload,
                is_delayed_removal,
            },
        );
    }

    /// Sorts and drains the actions from the queue.
    pub fn pop_action(&mut self, include_unload: bool) -> Option<QueuedAction<'gc>> {
        self.action_queue.iter_mut().find_map(|(priority, queue)| {
            if !include_unload && matches!(priority, ActionPriority::Unload) {
                None
            } else {
                queue.pop_front()
            }
        })
    }
}

impl Default for ActionQueue<'_> {
    fn default() -> Self {
        Self::new()
    }
}

/// Shared data used during rendering.
/// `Player` creates this when it renders a frame and passes it down to display objects.
///
/// As a convenience, this type can be deref-coerced to `Mutation<'gc>`, but note that explicitly
/// writing `context.gc()` can be sometimes necessary to satisfy the borrow checker.
pub struct RenderContext<'a, 'gc> {
    /// The renderer, used by the display objects to register themselves.
    pub renderer: &'a mut dyn RenderBackend,

    /// The command list, used by the display objects to draw themselves.
    pub commands: CommandList,

    /// Any offscreen draws that should be used to redraw a cacheAsBitmap
    pub cache_draws: &'a mut Vec<BitmapCacheEntry>,

    /// The GC context, used to perform any `Gc` writes that must occur during rendering.
    pub gc_context: &'gc Mutation<'gc>,

    /// The library, which provides access to fonts and other definitions when rendering.
    pub library: &'a mut Library<'gc>,

    /// The UI backend, used to detect user interactions and load device fonts.
    pub ui: &'a dyn UiBackend,

    /// The transform stack controls the matrix and color transform as we traverse the display hierarchy.
    pub transform_stack: &'a mut TransformStack,

    /// Whether we're rendering offscreen. This can disable some logic like Ruffle-side render culling
    pub is_offscreen: bool,

    /// Whether to use cacheAsBitmap, vs drawing everything explicitly
    pub use_bitmap_cache: bool,

    /// The current player's stage (including all loaded levels)
    pub stage: Stage<'gc>,

    /// The runtime we're emulating (Flash Player or AIR).
    pub player_runtime: PlayerRuntime,
}

impl<'gc> RenderContext<'_, 'gc> {
    /// Convenience method to retrieve the current GC context. Note that explicitly writing
    /// `self.gc_context` can be sometimes necessary to satisfy the borrow checker.
    #[inline(always)]
    pub fn gc(&self) -> &'gc Mutation<'gc> {
        self.gc_context
    }

    /// Draw a rectangle outline.
    ///
    /// The outline is contained within the given bounds.
    pub fn draw_rect_outline(&mut self, color: Color, bounds: Rectangle<Twips>, thickness: Twips) {
        let bounds = self.transform_stack.transform().matrix * bounds;
        let width = bounds.width().to_pixels() as f32;
        let height = bounds.height().to_pixels() as f32;
        let thickness_pixels = thickness.to_pixels() as f32;
        // Top
        self.commands.draw_rect(
            color,
            Matrix::create_box(width, thickness_pixels, bounds.x_min, bounds.y_min),
        );
        // Bottom
        self.commands.draw_rect(
            color,
            Matrix::create_box(
                width,
                thickness_pixels,
                bounds.x_min,
                bounds.y_max - thickness,
            ),
        );
        // Left
        self.commands.draw_rect(
            color,
            Matrix::create_box(thickness_pixels, height, bounds.x_min, bounds.y_min),
        );
        // Right
        self.commands.draw_rect(
            color,
            Matrix::create_box(
                thickness_pixels,
                height,
                bounds.x_max - thickness,
                bounds.y_min,
            ),
        );
    }
}

/// The type of action being run.
#[derive(Clone, Collect)]
#[collect(no_drop)]
pub enum ActionType<'gc> {
    /// Normal frame or event actions.
    Normal {
        bytecode: SwfSlice,
        name: &'static str,
    },

    /// AVM1 initialize clip event.
    Initialize {
        bytecode: SwfSlice,
        name: &'static str,
    },

    /// Construct a movie with a custom class or on(construct) events.
    Construct {
        constructor: Option<Avm1Object<'gc>>,
        events: Vec<SwfSlice>,
        /// Whether to call onConstruct after the construct event handlers.
        ///
        /// Timeline-instantiated clips use this. AVM1-script-created clips
        /// invoke onConstruct synchronously during instantiation instead.
        call_on_construct: bool,
    },

    /// Construct fresh AVM1 state before the old unload handlers run.
    ConstructAvm1UnloadedMovieClip {
        movie: SwfMovie<'gc>,
        generation: u32,
    },

    /// Publish the fresh AVM1 state after the old unload handlers run.
    FinishAvm1Unload {
        movie: SwfMovie<'gc>,
        object: Avm1Object<'gc>,
        generation: u32,
    },

    /// Perform unloadMovie after actions already queued for the current frame.
    PerformAvm1UnloadMovie {
        generation: u32,
        target: MovieClipReference<'gc>,
        resolver_base_clip: DisplayObject<'gc>,
    },

    /// Clear the per-script-state unload event guard after delayed removal.
    ClearAvm1UnloadEvent,

    /// An event handler method, e.g. `onEnterFrame`.
    Method {
        object: Avm1Object<'gc>,
        name: AvmString<'gc>,
        args: Vec<Avm1Value<'gc>>,
    },

    /// A system listener method.
    NotifyListeners {
        listener: AvmString<'gc>,
        method: AvmString<'gc>,
        args: Vec<Avm1Value<'gc>>,
    },
}

impl ActionType<'_> {
    fn priority(&self) -> ActionPriority {
        match self {
            ActionType::Initialize { .. } => ActionPriority::Initialize,
            ActionType::Construct { .. } | ActionType::ConstructAvm1UnloadedMovieClip { .. } => {
                ActionPriority::Construct
            }
            ActionType::PerformAvm1UnloadMovie { .. } => ActionPriority::Unload,
            _ => ActionPriority::Default,
        }
    }
}

impl fmt::Debug for ActionType<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ActionType::Normal { bytecode, name } => f
                .debug_struct("ActionType::Normal")
                .field("bytecode", bytecode)
                .field("name", name)
                .finish(),
            ActionType::Initialize { bytecode, name } => f
                .debug_struct("ActionType::Initialize")
                .field("bytecode", bytecode)
                .field("name", name)
                .finish(),
            ActionType::Construct {
                constructor,
                events,
                call_on_construct,
            } => f
                .debug_struct("ActionType::Construct")
                .field("constructor", constructor)
                .field("events", events)
                .field("call_on_construct", call_on_construct)
                .finish(),
            ActionType::ConstructAvm1UnloadedMovieClip { .. } => {
                f.write_str("ActionType::ConstructAvm1UnloadedMovieClip")
            }
            ActionType::FinishAvm1Unload { .. } => f.write_str("ActionType::FinishAvm1Unload"),
            ActionType::PerformAvm1UnloadMovie { .. } => {
                f.write_str("ActionType::PerformAvm1UnloadMovie")
            }
            ActionType::ClearAvm1UnloadEvent => f.write_str("ActionType::ClearAvm1UnloadEvent"),
            ActionType::Method { object, name, args } => f
                .debug_struct("ActionType::Method")
                .field("object", object)
                .field("name", name)
                .field("args", args)
                .finish(),
            ActionType::NotifyListeners {
                listener,
                method,
                args,
            } => f
                .debug_struct("ActionType::NotifyListeners")
                .field("listener", listener)
                .field("method", method)
                .field("args", args)
                .finish(),
        }
    }
}
