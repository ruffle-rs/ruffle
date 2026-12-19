//! Loader-info object

use crate::avm2::activation::Activation;
use crate::avm2::object::script_object::ScriptObjectData;
use crate::avm2::object::{EventObject, Object, StageObject, TObject};
use crate::avm2::{Avm2, Error};
use crate::context::UpdateContext;
use crate::display_object::{DisplayObject, TDisplayObject, TDisplayObjectContainer};
use crate::loader::ContentType;
use crate::tag_utils::{SwfMovie, SwfMovieData};
use core::fmt;
use gc_arena::barrier::unlock;
use gc_arena::{Collect, Gc, GcWeak, Mutation, lock::Lock};
use ruffle_common::utils::HasPrefixField;
use std::cell::Cell;

/// Represents a thing which can be loaded by a loader.
#[derive(Clone, Collect, Copy)]
#[collect(no_drop)]
pub enum LoaderStream<'gc> {
    /// An SWF movie that has not yet loaded.
    ///
    /// The main differences from `Swf` loader streams is that certain loader
    /// info properties are `null` until the SWF is fully loaded. Furthermore,
    /// the `DisplayObject` parameter is optional, to represent movies that do
    /// not yet have a root clip.
    ///
    /// While the `Stage` is not a loadable object, it has `loaderInfo`, with
    /// properties that roughly mirror an unloaded movie clip. Properties that
    /// are valid on `Stage.loaderInfo` will be pulled from the root SWF.
    ///
    /// The `bool` parameter indicates if this is the `Stage`'s loader info;
    /// this is because certain `Stage` properties are accessible even when the
    /// associated movie is not yet loaded.
    NotYetLoaded(SwfMovie<'gc>, Option<DisplayObject<'gc>>, bool),

    /// A loaded SWF movie.
    ///
    /// The associated `DisplayObject` is the root movieclip.
    Swf(SwfMovie<'gc>, DisplayObject<'gc>),
}

impl<'gc> LoaderStream<'gc> {
    pub fn movie(&self) -> SwfMovie<'gc> {
        match self {
            LoaderStream::NotYetLoaded(movie, _, _) => *movie,
            LoaderStream::Swf(movie, _) => *movie,
        }
    }
}

/// An Object which represents a loadable object, such as a SWF movie or image
/// resource.
#[derive(Collect, Clone, Copy)]
#[collect(no_drop)]
pub struct LoaderInfoObject<'gc>(pub Gc<'gc, LoaderInfoObjectData<'gc>>);

#[derive(Collect, Clone, Copy, Debug)]
#[collect(no_drop)]
pub struct LoaderInfoObjectWeak<'gc>(pub GcWeak<'gc, LoaderInfoObjectData<'gc>>);

impl fmt::Debug for LoaderInfoObject<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoaderInfoObject")
            .field("ptr", &Gc::as_ptr(self.0))
            .finish()
    }
}

#[derive(Collect, Clone, HasPrefixField)]
#[collect(no_drop)]
#[repr(C, align(8))]
pub struct LoaderInfoObjectData<'gc> {
    /// All normal script data.
    base: ScriptObjectData<'gc>,

    /// The loaded stream that this gets its info from.
    loaded_stream: Lock<LoaderStream<'gc>>,

    loader: Option<StageObject<'gc>>,

    /// Whether or not we've fired our 'init' event
    init_event_fired: Cell<bool>,

    /// Whether or not we've fired our 'complete' event
    complete_event_fired: Cell<bool>,

    /// The `EventDispatcher` used for `LoaderInfo.sharedEvents`.
    // FIXME: If we ever implement sandboxing, then ensure that we allow
    // events to be fired across security boundaries using this object.
    shared_events: Object<'gc>,

    uncaught_error_events: Object<'gc>,

    content_type: Cell<ContentType>,

    expose_content: Cell<bool>,

    errored: Cell<bool>,

    /// The `(loaded, total)` bytes of a download in progress, before the
    /// loaded data is processed.
    download_progress: Cell<Option<(usize, usize)>>,
}

impl<'gc> LoaderInfoObject<'gc> {
    /// Create a loader info object that has not yet been loaded.
    ///
    /// Use `None` as the root clip to indicate that this is the stage's loader
    /// info.
    pub fn not_yet_loaded(
        activation: &mut Activation<'_, 'gc>,
        movie: SwfMovie<'gc>,
        loader: Option<StageObject<'gc>>,
        root_clip: Option<DisplayObject<'gc>>,
        is_stage: bool,
    ) -> Result<Self, Error<'gc>> {
        let class = activation.avm2().classes().loaderinfo;
        let base = ScriptObjectData::new(class);

        let object = LoaderInfoObject(Gc::new(
            activation.gc(),
            LoaderInfoObjectData {
                base,
                loaded_stream: Lock::new(LoaderStream::NotYetLoaded(movie, root_clip, is_stage)),
                loader,
                init_event_fired: Cell::new(false),
                complete_event_fired: Cell::new(false),
                shared_events: activation
                    .context
                    .avm2
                    .classes()
                    .eventdispatcher
                    .construct(activation, &[])?
                    .as_object()
                    .unwrap(),
                uncaught_error_events: activation
                    .context
                    .avm2
                    .classes()
                    .uncaughterrorevents
                    .construct(activation, &[])?
                    .as_object()
                    .unwrap(),
                content_type: Cell::new(ContentType::Unknown),
                expose_content: Cell::new(false),
                errored: Cell::new(false),
                download_progress: Cell::new(None),
            },
        ));

        Ok(object)
    }

    pub fn loader(self) -> Option<StageObject<'gc>> {
        self.0.loader
    }

    pub fn shared_events(self) -> Object<'gc> {
        self.0.shared_events
    }

    pub fn uncaught_error_events(self) -> Object<'gc> {
        self.0.uncaught_error_events
    }

    /// Gets the `ContentType`, 'hiding' it by returning `ContentType::Unknown`
    /// if we haven't yet fired the 'init' event. The real ContentType first becomes
    /// visible to ActionScript in the 'init' event.
    pub fn content_type_hide_before_init(self) -> ContentType {
        if self.0.init_event_fired.get() {
            self.0.content_type.get()
        } else {
            ContentType::Unknown
        }
    }

    pub fn set_errored(self, val: bool) {
        self.0.errored.set(val);
    }

    pub fn errored(self) -> bool {
        self.0.errored.get()
    }

    /// The `(loaded, total)` bytes of a download in progress, if any.
    pub fn download_progress(self) -> Option<(usize, usize)> {
        self.0.download_progress.get()
    }

    pub fn set_download_progress(self, progress: Option<(usize, usize)>) {
        self.0.download_progress.set(progress);
    }

    /// Clears the progress of the download, returning the last one.
    pub fn take_download_progress(self) -> Option<(usize, usize)> {
        self.0.download_progress.take()
    }

    pub fn init_event_fired(self) -> bool {
        self.0.init_event_fired.get()
    }

    pub fn reset_init_and_complete_events(self) {
        self.0.init_event_fired.set(false);
        self.0.complete_event_fired.set(false);
    }

    /// Fires the 'init' and 'complete' events if they haven't been fired yet.
    /// Returns `true` if both events have been fired (either as a result of
    /// this call, or due to a previous call).
    pub fn fire_init_and_complete_events(
        self,
        context: &mut UpdateContext<'gc>,
        status: u16,
        redirected: bool,
    ) -> bool {
        self.0.expose_content.set(true);
        if !self.0.init_event_fired.get() {
            self.0.init_event_fired.set(true);

            // TODO - 'init' should be fired earlier during the download.
            // Right now, we fire it when downloading is fully completed.
            let init_evt = EventObject::bare_default_event(context, "init");
            Avm2::dispatch_event(context, init_evt, self.into());
        }

        if !self.0.complete_event_fired.get() {
            // NOTE: We have to check load progress here because this function
            // is called unconditionally at the end of every frame.
            let (should_complete, from_bytes) = match self.0.loaded_stream.get() {
                LoaderStream::Swf(movie, root) => (
                    root.as_movie_clip()
                        .map(|mc| mc.loaded_bytes() as i32 >= mc.total_bytes())
                        .unwrap_or(true),
                    movie.is_from_bytes(),
                ),
                _ => (false, false),
            };

            if should_complete {
                // Set first: a goto in any of the handlers below runs a nested frame,
                // which calls us again and would fire these events a second time.
                self.0.complete_event_fired.set(true);

                let mut activation = Activation::from_nothing(context);

                // The root movie's final 'progress' event, which Flash fires between
                // 'init' and 'complete'. `Player::preload` leaves it to us: the root
                // movie usually finishes preloading before its first frame runs, so
                // a preloader that starts listening there would never see 100%.
                if self.0.loader.is_none()
                    && let LoaderStream::Swf(movie, _) = self.0.loaded_stream.get()
                {
                    let total_len = movie.compressed_len();
                    let progress_evt = EventObject::progress_event(
                        &mut activation,
                        "progress",
                        total_len,
                        total_len,
                    );
                    Avm2::dispatch_event(activation.context, progress_evt, self.into());
                }

                if !from_bytes {
                    let http_status_evt =
                        EventObject::http_status_event(&mut activation, status, redirected);

                    Avm2::dispatch_event(context, http_status_evt, self.into());
                }

                let complete_evt = EventObject::bare_default_event(context, "complete");
                Avm2::dispatch_event(context, complete_evt, self.into());
                return true;
            }
            return false;
        }
        true
    }

    /// Unwrap this object's loader stream
    pub fn loader_stream(self) -> LoaderStream<'gc> {
        self.0.loaded_stream.get()
    }

    pub fn expose_content(self) -> bool {
        self.0.expose_content.get()
    }

    /// Makes the 'content' visible to ActionScript.
    /// This is used by certain special loaders (the stage and root movie),
    /// which expose the loaded content before the 'init' event is fired.
    pub fn set_expose_content(self) {
        self.0.expose_content.set(true);
    }

    pub fn set_loader_stream(&self, stream: LoaderStream<'gc>, mc: &Mutation<'gc>) {
        unlock!(Gc::write(mc, self.0), LoaderInfoObjectData, loaded_stream).set(stream);
    }

    pub fn set_content_type(self, content_type: ContentType) {
        self.0.content_type.set(content_type);
    }

    pub fn unload(self, context: &mut UpdateContext<'gc>) {
        let mut loader = self
            .0
            .loader
            .expect("LoaderInfo must have been created by Loader")
            .display_object()
            .as_container()
            .unwrap();

        let content = loader.child_by_index(0);

        if content.is_some() {
            let unload_evt = EventObject::bare_default_event(context, "unload");
            Avm2::dispatch_event(context, unload_evt, self.into());
        }

        // Reset properties
        let movie = &context.root_swf;
        let empty_swf = SwfMovie::new(
            context.gc(),
            SwfMovieData::empty(movie.version(), Some(movie.url().into())),
        );
        let loader_stream = LoaderStream::NotYetLoaded(empty_swf, None, false);
        self.set_loader_stream(loader_stream, context.gc());
        self.set_errored(false);
        self.set_download_progress(None);
        self.reset_init_and_complete_events();

        // Remove the Loader's content element if it exists.
        if let Some(child) = content {
            loader.remove_child(context, child);
        }
    }
}

impl<'gc> TObject<'gc> for LoaderInfoObject<'gc> {
    fn gc_base(&self) -> Gc<'gc, ScriptObjectData<'gc>> {
        HasPrefixField::as_prefix_gc(self.0)
    }
}
