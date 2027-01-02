//! Management of async loaders

use crate::avm1::MovieClipReference;
use crate::avm1::globals::file_reference::FileReferenceObject as Avm1FileReferenceObject;
use crate::avm1::globals::object::broadcast_internal;
use crate::avm1::{Activation, ActivationIdentifier};
use crate::avm1::{Attribute, Avm1};
use crate::avm1::{ExecutionReason, NativeObject};
use crate::avm1::{Object, ObjectHandle, Value};
use crate::avm2::bytearray::ByteArrayStorage;
use crate::avm2::globals::flash::utils::byte_array::strip_bom;
use crate::avm2::object::{
    ByteArrayObject, EventObject as Avm2EventObject, FileReferenceObject,
    FileReferenceObjectHandle, LoaderInfoObject, LoaderStream, ScriptObject as Avm2ScriptObject,
    ScriptObjectHandle as Avm2ScriptObjectHandle, SoundLoadingState, SoundObject,
    SoundObjectHandle, TObject as _,
};
use crate::avm2::{
    Activation as Avm2Activation, Avm2, BitmapDataObject, Domain as Avm2Domain,
    Object as Avm2Object, Value as Avm2Value,
};
use crate::avm2_stub_method_context;
use crate::backend::navigator::{
    ErrorResponse, FetchReason, OwnedFuture, Request, SuccessResponse,
};
use crate::backend::ui::{
    DialogResultFuture, FileDialogResult, MultiDialogResultFuture, MultiFileDialogResult,
};
use crate::bitmap::bitmap_data::BitmapData;
use crate::bitmap::bitmap_data::Color;
use crate::context::{ActionQueue, ActionType, UpdateContext};
use crate::display_object::{
    DisplayObject, MovieClip, MovieClipHandle, TDisplayObject, TDisplayObjectContainer,
    TInteractiveObject,
};
use crate::events::ClipEvent;
use crate::limits::ExecutionLimit;
use crate::player::{Player, PostFrameCallback};
use crate::streams::{NetStream, NetStreamHandle};
use crate::string::{AvmString, StringContext};
use crate::tag_utils::{SwfMovie, SwfMovieData};
use crate::vminterface::Instantiator;
use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};
use gc_arena::Collect;
use indexmap::IndexMap;
use memchr::memmem;
use ruffle_common::tag_utils::LoadBytesInfo;
use ruffle_macros::istr;
use ruffle_render::utils::{JpegTagFormat, determine_jpeg_tag_format};
use slotmap::{SlotMap, new_key_type};
use std::fmt;
use std::str::FromStr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use swf::read::{extract_swz, read_compression_type};
use thiserror::Error;
use url::{ParseError, Url, form_urlencoded};

new_key_type! {
    pub struct LoaderHandle;
}

/// The depth of AVM1 movies that AVM2 loads.
const LOADER_INSERTED_AVM1_DEPTH: i32 = -0xF000;

/// How Ruffle should load movies.
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoadBehavior {
    /// Allow movies to execute before they have finished loading.
    ///
    /// Frames/bytes loaded values will tick up normally and progress events
    /// will be fired at regular intervals. Movie preload animations will play
    /// normally.
    Streaming,

    /// Delay execution of loaded movies until they have finished loading.
    ///
    /// Movies will see themselves load immediately. Preload animations will be
    /// skipped. This may break movies that depend on loading during execution.
    Delayed,

    /// Block Ruffle until movies have finished loading.
    ///
    /// This has the same implications as `Delay`, but tag processing will be
    /// done synchronously. Complex movies will visibly block the player from
    /// accepting user input and the application will appear to freeze.
    Blocking,
}

impl fmt::Display for LoadBehavior {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            LoadBehavior::Streaming => "streaming",
            LoadBehavior::Delayed => "delayed",
            LoadBehavior::Blocking => "blocking",
        })
    }
}

pub struct ParseEnumError;

impl FromStr for LoadBehavior {
    type Err = ParseEnumError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let behavior = match s {
            "streaming" => LoadBehavior::Streaming,
            "delayed" => LoadBehavior::Delayed,
            "blocking" => LoadBehavior::Blocking,
            _ => return Err(ParseEnumError),
        };
        Ok(behavior)
    }
}

/// Enumeration of all content types that `Loader` can handle.
///
/// This is a superset of `JpegTagFormat`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContentType {
    Swf,
    Jpeg,
    JpegXr,
    Png,
    Gif,
    Unknown,
}

impl From<JpegTagFormat> for ContentType {
    fn from(jtf: JpegTagFormat) -> Self {
        match jtf {
            JpegTagFormat::Jpeg => Self::Jpeg,
            JpegTagFormat::JpegXr => Self::JpegXr,
            JpegTagFormat::Png => Self::Png,
            JpegTagFormat::Gif => Self::Gif,
            JpegTagFormat::Unknown => Self::Unknown,
        }
    }
}

impl fmt::Display for ContentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Swf => write!(f, "SWF"),
            Self::Jpeg => write!(f, "JPEG"),
            Self::JpegXr => write!(f, "JPEG-XR"),
            Self::Png => write!(f, "PNG"),
            Self::Gif => write!(f, "GIF"),
            Self::Unknown => write!(f, "Unknown"),
        }
    }
}

impl ContentType {
    fn sniff(data: &[u8]) -> ContentType {
        if read_compression_type(data).is_ok() {
            ContentType::Swf
        } else {
            determine_jpeg_tag_format(data).into()
        }
    }

    /// Assert that content is of a given type, and error otherwise.
    fn expect(self, expected: Self) -> Result<Self, Error> {
        if self == expected {
            Ok(self)
        } else {
            Err(Error::UnexpectedData(expected, self))
        }
    }
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("Load cancelled")]
    Cancelled,

    #[error("HTTP Status is not OK: {0} status: {1} redirected: {2} length: {3}")]
    HttpNotOk(String, u16, bool, u64),

    /// The domain could not be resolved, either because it is invalid or a DNS error occurred
    #[error("Domain resolution failure: {0}")]
    InvalidDomain(String),

    #[error("Blocked host: {0}")]
    BlockedHost(String),

    #[error("Invalid SWF: {0}")]
    InvalidSwf(#[from] swf::error::Error),

    #[error("Invalid bitmap")]
    InvalidBitmap(#[from] ruffle_render::error::Error),

    #[error("Invalid sound: {0}")]
    InvalidSound(#[from] crate::backend::audio::DecodeError),

    #[error("Unexpected content of type {1}, expected {0}")]
    UnexpectedData(ContentType, ContentType),

    #[error("Could not fetch: {0:?}")]
    FetchError(String),

    // TODO: We can't support lifetimes on this error object yet (or we'll need some backends inside
    // the GC arena). We're losing info here. How do we fix that?
    #[error("Error running avm1 script: {0}")]
    Avm1Error(String),

    #[error("System I/O error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("Cannot parse integer value: {0}")]
    ParseIntError(#[from] std::num::ParseIntError),
}

impl From<crate::avm1::Error<'_>> for Error {
    fn from(error: crate::avm1::Error<'_>) -> Self {
        Error::Avm1Error(error.to_string())
    }
}

#[derive(Collect, Clone, Copy)]
#[collect(no_drop)]
struct DeferredAvm1Unload<'gc> {
    generation: u32,
    target: MovieClipReference<'gc>,
    resolver_base_clip: DisplayObject<'gc>,
    terminal_progress: bool,
}

#[derive(Collect, Clone, Copy)]
#[collect(require_static)]
enum Avm1LoaderCallbackPhase {
    None,
    LoadStart,
    LoadProgress { is_terminal: bool },
}

#[derive(Collect, Clone, Copy)]
#[collect(no_drop)]
enum Avm1LoaderUnloadRequest<'gc> {
    None,
    LoadStart,
    LoadProgress(DeferredAvm1Unload<'gc>),
    CompletedWithoutLoadInit,
}

/// Holds all in-progress loads for the player.
#[derive(Collect)]
#[collect(no_drop)]
pub struct LoadManager<'gc>(SlotMap<LoaderHandle, MovieLoader<'gc>>);

impl<'gc> LoadManager<'gc> {
    /// Construct a new `LoadManager`.
    pub fn new() -> Self {
        Self(SlotMap::with_key())
    }

    /// Add a new loader to the `LoadManager`.
    ///
    /// Returns the loader handle for later inspection. A loader handle is
    /// valid for as long as the load operation.
    ///
    /// After the load finishes, the loader should be removed (and the handle
    /// invalidated). This can be done with remove_loader.
    /// Movie loaders are removed automatically after the loader status is set
    /// accordingly.
    pub fn add_loader(&mut self, loader: MovieLoader<'gc>) -> LoaderHandle {
        self.0.insert(loader)
    }

    /// Cancel outstanding AVM1 movie loads targeting the given clip.
    ///
    /// Keep the loader registered until onLoadStart has been dispatched.
    pub fn cancel_avm1_loads_into(&mut self, target_clip: DisplayObject<'gc>) {
        for loader in self.0.values_mut() {
            if DisplayObject::ptr_eq(loader.target_clip, target_clip)
                && matches!(&loader.vm_data, MovieLoaderVMData::Avm1 { .. })
                && !loader.load_start_dispatched
            {
                loader.cancelled = true;
            }
        }
    }

    pub fn cancel_started_avm1_loads_into(&mut self, target_clip: DisplayObject<'gc>) {
        for loader in self.0.values_mut() {
            if DisplayObject::ptr_eq(loader.target_clip, target_clip)
                && matches!(&loader.vm_data, MovieLoaderVMData::Avm1 { .. })
                && loader.load_start_dispatched
                && loader.movie.is_none()
            {
                loader.cancelled = true;
            }
        }
    }

    /// Record an unload request made from MovieClipLoader.onLoadStart.
    pub fn mark_avm1_unload_during_load_start(&mut self, target_clip: DisplayObject<'gc>) {
        for loader in self.0.values_mut() {
            if DisplayObject::ptr_eq(loader.target_clip, target_clip)
                && matches!(&loader.vm_data, MovieLoaderVMData::Avm1 { .. })
                && matches!(loader.callback_phase, Avm1LoaderCallbackPhase::LoadStart)
            {
                loader.avm1_unload_request = Avm1LoaderUnloadRequest::LoadStart;
                break;
            }
        }
    }

    /// Defer an unload requested by onLoadProgress until after onLoadComplete.
    ///
    /// Flash continues the incremental preload after unloadMovie is called from
    /// onLoadProgress. A terminal progress callback allows the normal onLoadInit
    /// event; an earlier partial-progress callback suppresses onLoadInit. The
    /// target's onUnload callback follows onLoadComplete.
    pub fn defer_avm1_unload_during_progress(
        &mut self,
        target_clip: DisplayObject<'gc>,
        generation: u32,
        target: MovieClipReference<'gc>,
        resolver_base_clip: DisplayObject<'gc>,
    ) -> bool {
        for loader in self.0.values_mut() {
            if DisplayObject::ptr_eq(loader.target_clip, target_clip)
                && matches!(&loader.vm_data, MovieLoaderVMData::Avm1 { .. })
                && matches!(
                    loader.callback_phase,
                    Avm1LoaderCallbackPhase::LoadProgress { .. }
                )
            {
                let Avm1LoaderCallbackPhase::LoadProgress {
                    is_terminal: terminal_progress,
                } = loader.callback_phase
                else {
                    unreachable!()
                };
                loader.avm1_unload_request =
                    Avm1LoaderUnloadRequest::LoadProgress(DeferredAvm1Unload {
                        generation,
                        target,
                        resolver_base_clip,
                        terminal_progress,
                    });
                return true;
            }
        }

        false
    }

    /// Remove a completed loader.
    /// This is used to remove a loader after the loading or unloading process has completed.
    pub fn remove_loader(&mut self, handle: LoaderHandle) {
        self.0.remove(handle);
    }

    /// Retrieve a loader by handle.
    pub fn get_loader(&self, handle: LoaderHandle) -> Option<&MovieLoader<'gc>> {
        self.0.get(handle)
    }

    /// Retrieve a loader by handle for mutation.
    pub fn get_loader_mut(&mut self, handle: LoaderHandle) -> Option<&mut MovieLoader<'gc>> {
        self.0.get_mut(handle)
    }

    /// Whether a movie loader targeting `clip` is still around, i.e. `clip` is
    /// being loaded into, or its loaded content hasn't finished its first frame yet.
    pub fn is_loading_into(&self, clip: DisplayObject<'gc>) -> bool {
        self.0
            .values()
            .any(|loader| DisplayObject::ptr_eq(loader.target_clip, clip))
    }

    /// Checks if the target clip on the given handle's loader
    /// has been `avm1_removed()`. If so, it will set the `loader_status`
    /// to `Failed` and return `true`.
    /// This is used to prevent a loaded movie from executing
    /// if its target clip was removed before it finished loading.
    // TODO: Does this need adjusted for clip unloading?
    // (see the avm1/load_cancel_via_unloadclip and avm1/load_cancel_via_unloadmovie tests)
    pub fn load_cancelled_avm1(&mut self, handle: LoaderHandle) -> bool {
        match self.get_loader_mut(handle) {
            Some(MovieLoader {
                loader_status,
                target_clip,
                ..
            }) => {
                if target_clip.avm1_removed() {
                    *loader_status = LoaderStatus::Failed;
                    return true;
                }
            }
            _ => unreachable!(),
        }
        false
    }

    /// Kick off a movie clip load.
    ///
    /// Returns the loader's async process, which you will need to spawn.
    pub fn load_movie_into_clip(
        &mut self,
        player: Arc<Mutex<Player>>,
        target_clip: DisplayObject<'gc>,
        request: Request,
        loader_url: Option<String>,
        vm_data: MovieLoaderVMData<'gc>,
    ) -> OwnedFuture<(), Error> {
        // When an AVM2 movie loads an AVM1 movie, that AVM1 movie cannot load
        // another movie over itself, as in loadMovie(..., _root). Attempts to
        // do so will be silently ignored.
        //
        // However, if the AVM1 movie uses MovieClipLoader.loadClip to load into
        // its _root, FP32 will segfault. We don't reproduce that behavior.
        if matches!(vm_data, MovieLoaderVMData::Avm1 { .. }) {
            // This check works because the only time AVM1 can access an MC with
            // `loader_info` set is when that MC is the root MC of an AVM1 movie
            // that was loaded by AVM2
            if target_clip
                .as_movie_clip()
                .and_then(|mc| mc.loader_info())
                .is_some()
            {
                // Return a future that does nothing
                return Box::pin(async move { Ok(()) });
            }
        }

        if matches!(&vm_data, MovieLoaderVMData::Avm1 { .. })
            && let Some(mc) = target_clip.as_movie_clip()
        {
            mc.cancel_avm1_unload_movie();
        }

        let loader = MovieLoader {
            target_clip,
            vm_data,
            loader_status: LoaderStatus::Pending,
            movie: None,
            cancelled: false,
            load_start_dispatched: false,
            callback_phase: Avm1LoaderCallbackPhase::None,
            avm1_unload_request: Avm1LoaderUnloadRequest::None,
            network_load: false,
            has_reported_progress: false,
        };

        let handle = self.add_loader(loader);

        MovieLoader::movie_loader(handle, player, request, loader_url)
    }

    pub fn load_asset_movie(
        uc: &UpdateContext<'gc>,
        request: Request,
        importer_movie: MovieClip<'gc>,
    ) -> OwnedFuture<(), Error> {
        // TODO: Observe more closely how this should behave in AVM2.
        // It looks like AVM2 is more strict than AVM1 regarding when
        // something is not a valid import, and doesn't continue
        // executing when that is the case(?).
        let player = uc.player_handle();
        let importer_movie = MovieClipHandle::stash(uc, importer_movie);

        Box::pin(async move {
            let fetch = player.lock().unwrap().fetch(request, FetchReason::LoadSwf);

            match wait_for_full_response(fetch).await {
                // TODO: In some cases, if the fetched url is a directory,
                // FP will ignore it and continue to execute the movie.
                Ok((body, url, _status, _redirected)) => {
                    let content_type = ContentType::sniff(&body);
                    tracing::info!("Loading imported movie: {:?}", url);

                    player.lock().unwrap().mutate_with_update_context(|uc| {
                        let importer_movie = importer_movie.fetch(uc);

                        if matches!(content_type, ContentType::Swf) {
                            let movie = SwfMovieData::from_data(
                                &body,
                                url.clone(),
                                Some(url.clone()),
                                None,
                            )
                            .expect("Could not load movie");

                            let movie = SwfMovie::new(uc.gc(), movie);

                            let clip = MovieClip::new_import_assets(uc, movie, importer_movie);

                            clip.set_cur_preload_frame(0);
                            let mut execution_limit = ExecutionLimit::none();

                            tracing::debug!("Preloading swf to run exports {:?}", url);

                            // Create library for exports before preloading
                            uc.library.library_for_movie_mut(clip.movie());
                            let res = clip.preload(uc, &mut execution_limit);
                            tracing::debug!(
                                "Preloaded swf to run exports result {:?} {}",
                                url,
                                res
                            );
                        } else {
                            tracing::warn!(
                                "Unsupported content type for ImportAssets: {:?}",
                                content_type
                            );
                        }

                        importer_movie.finish_importing();
                    });
                    Ok(())
                }
                Err(e) => Err(Error::FetchError(format!(
                    "Could not fetch: {:?} because {:?}",
                    e.url, e.error
                ))),
            }
        })
    }

    /// Kick off a movie clip load.
    ///
    /// Returns the loader's async process, which you will need to spawn.
    pub fn load_movie_into_clip_bytes(
        context: &mut UpdateContext<'gc>,
        target_clip: DisplayObject<'gc>,
        bytes: Vec<u8>,
        loader_url: String,
        vm_data: MovieLoaderVMData<'gc>,
    ) -> Result<(), Error> {
        let loader = MovieLoader {
            target_clip,
            vm_data,
            loader_status: LoaderStatus::Pending,
            movie: None,
            cancelled: false,
            load_start_dispatched: false,
            callback_phase: Avm1LoaderCallbackPhase::None,
            avm1_unload_request: Avm1LoaderUnloadRequest::None,
            network_load: false,
            has_reported_progress: false,
        };
        let handle = context.load_manager.add_loader(loader);
        MovieLoader::movie_loader_bytes(handle, context, loader_url, bytes)
    }

    /// Fires the `onLoad` listener event for every MovieClip that has been
    /// initialized (ran its first frame).
    ///
    /// This also removes all movie loaders that have completed.
    pub fn movie_clip_on_load(
        &mut self,
        queue: &mut ActionQueue<'gc>,
        strings: &StringContext<'gc>,
    ) {
        // FIXME: This relies on the iteration order of the slotmap, which
        // is not defined. The container should be replaced with something
        // that preserves insertion order, such as `LinkedHashMap` -
        // unfortunately that doesn't provide automatic key generation.
        let mut loaders: Vec<_> = self.0.keys().collect();
        // `SlotMap` doesn't provide reverse iteration, so reversing afterwards.
        loaders.reverse();

        // Removing the keys from `loaders` whose movie hasn't loaded yet.
        loaders.retain(|handle| {
            self.0
                .get_mut(*handle)
                .expect("valid key")
                .movie_clip_loaded(queue, strings)
        });

        // Cleaning up the loaders that are done.
        for index in loaders {
            self.0.remove(index);
        }
    }

    /// Process tags on all loaders in the Parsing phase.
    ///
    /// Returns true if *all* loaders finished preloading.
    pub fn preload_tick(context: &mut UpdateContext<'gc>, limit: &mut ExecutionLimit) -> bool {
        let mut did_finish = true;
        let handles: Vec<_> = context.load_manager.0.iter().map(|(h, _)| h).collect();

        for handle in handles {
            let status = match context.load_manager.get_loader_mut(handle) {
                Some(loader) if loader.cancelled => {
                    loader.loader_status = LoaderStatus::Failed;
                    Some(LoaderStatus::Failed)
                }
                Some(loader) => Some(loader.loader_status),
                None => None,
            };

            if matches!(status, Some(LoaderStatus::Parsing)) {
                match MovieLoader::preload_tick(handle, context, limit, 0, false) {
                    Ok(f) => did_finish = did_finish && f,
                    Err(e) => tracing::error!("Error encountered while preloading movie: {}", e),
                }
            }
        }

        did_finish
    }

    pub fn run_exit_frame(context: &mut UpdateContext<'gc>) {
        // The root movie might not have come from a loader, so check it separately.
        // `fire_init_and_complete_events` is idempotent, so we unconditionally call it here
        if let Some(movie) = context
            .stage
            .child_by_index(0)
            .and_then(|o| o.as_movie_clip())
        {
            movie.try_fire_loaderinfo_events(context);
        }
        let handles: Vec<_> = context.load_manager.0.iter().map(|(h, _)| h).collect();
        for handle in handles {
            if let Some(MovieLoader { target_clip, .. }) = context.load_manager.get_loader(handle)
                && let Some(movie) = target_clip.as_movie_clip()
                && movie.try_fire_loaderinfo_events(context)
            {
                context.load_manager.remove_loader(handle)
            }
        }
    }
}

impl Default for LoadManager<'_> {
    fn default() -> Self {
        Self::new()
    }
}

async fn wait_for_full_response(
    response: OwnedFuture<Box<dyn SuccessResponse>, ErrorResponse>,
) -> Result<(Vec<u8>, String, u16, bool), ErrorResponse> {
    let response = response.await?;
    let url = response.url().to_string();
    let status = response.status();
    let redirected = response.redirected();
    let body = response.body().await;

    match body {
        Ok(body) => Ok((body, url, status, redirected)),
        Err(error) => Err(ErrorResponse { url, error }),
    }
}

/// The completion status of a `Loader` loading a movie.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoaderStatus {
    /// The movie hasn't been loaded yet.
    Pending,
    /// The movie is currently being parsed (e.g. mc.preload)
    Parsing,
    /// The movie loaded successfully.
    Succeeded,
    /// An error occurred while loading the movie.
    Failed,
}

#[derive(Collect, Clone, Copy)]
#[collect(no_drop)]
pub enum MovieLoaderVMData<'gc> {
    Avm1 {
        broadcaster: Option<Object<'gc>>,

        /// The clip that loads the movie.
        ///
        /// Used as base clip for invoking loader events.
        base_clip: DisplayObject<'gc>,
    },
    Avm2 {
        loader_info: LoaderInfoObject<'gc>,

        /// The context of the SWF being loaded.
        context: Option<Avm2Object<'gc>>,

        /// The default domain this SWF will use.
        default_domain: Avm2Domain<'gc>,

        /// Extra information; provided only if the SWF was loaded using
        /// `Loader.loadBytes`.
        #[collect(require_static)]
        load_bytes_info: Option<LoadBytesInfo>,
    },
}

impl MovieLoaderVMData<'_> {
    fn load_bytes_info(&self) -> Option<LoadBytesInfo> {
        match self {
            MovieLoaderVMData::Avm2 {
                load_bytes_info, ..
            } => *load_bytes_info,
            _ => None,
        }
    }
}

/// A struct that holds the state for asynchronous movie loads.
#[derive(Collect)]
#[collect(no_drop)]
pub struct MovieLoader<'gc> {
    /// The target movie clip to load the movie into.
    target_clip: DisplayObject<'gc>,

    // Virtual-machine specific data (AVM1 or AVM2)
    vm_data: MovieLoaderVMData<'gc>,

    /// Indicates the completion status of this loader.
    ///
    /// This flag exists to prevent a situation in which loading a movie
    /// into a clip that has not yet fired its Load event causes the
    /// loader to be prematurely removed. This flag is only set when either
    /// the movie has been replaced (and thus Load events can be trusted)
    /// or an error has occurred (in which case we don't care about the
    /// loader anymore).
    #[collect(require_static)]
    loader_status: LoaderStatus,

    /// The SWF being loaded.
    ///
    /// This is only available if the asynchronous loader path has
    /// completed and we expect the Player to periodically tick preload
    /// until loading completes.
    movie: Option<SwfMovie<'gc>>,

    /// Whether this AVM1 load was canceled before onLoadStart was dispatched.
    cancelled: bool,

    /// Whether the onLoadStart callback has begun.
    ///
    /// Flash does not cancel a started load immediately from this callback. The
    /// deferred unload cancels it only if its response has not been processed yet.
    load_start_dispatched: bool,

    /// The AVM1 listener callback currently being invoked, if any.
    callback_phase: Avm1LoaderCallbackPhase,

    /// An unloadMovie request made during an AVM1 loader callback.
    avm1_unload_request: Avm1LoaderUnloadRequest<'gc>,

    /// Whether this load uses network-style MovieClipLoader progress semantics.
    network_load: bool,

    /// Whether the loader has dispatched any progress callback yet.
    has_reported_progress: bool,
}

impl<'gc> MovieLoader<'gc> {
    fn replace_root_movie(&mut self, new_root: DisplayObject<'gc>) {
        self.target_clip = new_root;
        if let MovieLoaderVMData::Avm1 { base_clip, .. } = &mut self.vm_data {
            *base_clip = new_root;
        }
    }

    /// Process tags on a loaded movie.
    ///
    /// Does nothing unless the movie is ready to be preloaded. Movies which
    /// complete their preload will fire all events and be removed from the
    /// load manager queue.
    ///
    /// Returns true if the movie finished preloading.
    ///
    /// Returns any AVM errors encountered while sending events to user code.
    fn preload_tick(
        handle: LoaderHandle,
        context: &mut UpdateContext<'gc>,
        limit: &mut ExecutionLimit,
        status: u16,
        redirected: bool,
    ) -> Result<bool, Error> {
        let mc = match context.load_manager.get_loader(handle) {
            Some(Self {
                target_clip,
                movie,
                vm_data,
                ..
            }) => {
                let from_bytes = vm_data.load_bytes_info().is_some();

                if movie.is_none() {
                    //Non-SWF load or file not loaded yet
                    return Ok(false);
                }

                // Loader.loadBytes movies never participate in preloading
                if from_bytes {
                    return Ok(true);
                }

                if target_clip.as_movie_clip().is_none() {
                    // Non-movie-clip loads should not be handled in preload_tick
                    tracing::error!("Cannot preload non-movie-clip loader");
                    return Ok(false);
                }

                *target_clip
            }
            None => return Err(Error::Cancelled),
        };

        let mc = mc.as_movie_clip().unwrap();

        let did_finish = mc.preload(context, limit);

        let loaded_bytes = mc.compressed_loaded_bytes() as usize;
        let total_bytes = mc.compressed_total_bytes() as usize;
        let (is_network_mcl, has_reported_progress) = context
            .load_manager
            .get_loader(handle)
            .map(|loader| {
                (
                    loader.network_load
                        && matches!(
                            loader.vm_data,
                            MovieLoaderVMData::Avm1 {
                                broadcaster: Some(_),
                                ..
                            }
                        ),
                    loader.has_reported_progress,
                )
            })
            .unwrap_or((false, false));

        // A network-sandboxed test movie can be run from file:// by the
        // conformance harness, but its relative loads still model HTTP loads.
        // Match the two progress callbacks Flash sends when such a load
        // completes on its first preload tick.
        if did_finish && is_network_mcl && !has_reported_progress {
            MovieLoader::movie_loader_progress(handle, context, loaded_bytes, total_bytes, false)?;
            MovieLoader::movie_loader_progress(handle, context, loaded_bytes, total_bytes, true)?;
        } else {
            MovieLoader::movie_loader_progress(
                handle,
                context,
                loaded_bytes,
                total_bytes,
                did_finish,
            )?;
        }

        if did_finish {
            MovieLoader::movie_loader_complete(
                handle,
                context,
                Some(mc.into()),
                status,
                redirected,
            )?;
        }

        Ok(did_finish)
    }

    /// Construct a future for the given movie loader.
    ///
    /// The given future should be passed immediately to an executor; it will
    /// take responsibility for running the loader to completion.
    fn movie_loader(
        handle: LoaderHandle,
        player: Arc<Mutex<Player>>,
        request: Request,
        loader_url: Option<String>,
    ) -> OwnedFuture<(), Error> {
        Box::pin(async move {
            let request_url = request.url().to_string();
            let resolved_url = player.lock().unwrap().navigator().resolve_url(&request_url);

            let mut replacing_root_movie = false;
            let cancelled_before_start =
                player.lock().unwrap().update(|uc| -> Result<bool, Error> {
                    let (clip, cancelled) = match uc.load_manager.get_loader(handle) {
                        Some(loader) => (loader.target_clip, loader.cancelled),
                        None => return Err(Error::Cancelled),
                    };

                    if cancelled {
                        // Flash still dispatches onLoadStart for a load that
                        // is canceled before this loading task begins.
                        MovieLoader::movie_loader_start(handle, uc)?;

                        if let Some(loader) = uc.load_manager.get_loader_mut(handle) {
                            loader.loader_status = LoaderStatus::Failed;
                        }

                        return Ok(true);
                    }

                    if uc.load_manager.load_cancelled_avm1(handle) {
                        tracing::warn!("movie_loader: Target clip was already AVM1 removed");
                        return Err(Error::Cancelled);
                    }

                    replacing_root_movie = uc
                        .stage
                        .root_clip()
                        .is_some_and(|root| DisplayObject::ptr_eq(clip, root));

                    if let Some(mc) = clip.as_movie_clip() {
                        // An empty script-created target has no loaded content to unload.
                        // In particular, do not dispatch its onUnload or clear its script
                        // properties before onLoadStart; Flash keeps that state until an
                        // explicit unloadMovie or the replacement content is ready.
                        let is_empty_script_created_target = mc.id() == 0
                            && mc.is_empty()
                            && mc
                                .parent()
                                .and_then(|parent| parent.as_movie_clip())
                                .is_some_and(|parent| {
                                    SwfMovie::ptr_eq(&mc.movie(), &parent.movie())
                                });

                        if !mc.movie().is_action_script_3() {
                            if !is_empty_script_created_target {
                                mc.avm1_unload(uc, true);
                                // Run onUnload before clearing properties or replacing the movie,
                                // which would otherwise discard the old object's queued handler.
                                Player::run_actions(uc);
                                mc.reset_avm1_unload_event();
                            }

                            // Clear deletable properties on the target before loading.
                            // Properties written during the subsequent onLoad events will persist.
                            // An empty script-created target has no loaded content to unload,
                            // but keep its onUnload handler for a later unloadMovie request.
                            // Note: skip this step when we can't execute code (swf_version is 0).
                            //   This will happen in case we're replacing an error movie.
                            if let Some(clip_object) = mc.object1()
                                && mc.swf_version() > 0
                            {
                                let on_unload_key = istr!(uc, "onUnload");
                                let mut activation = Activation::from_nothing(
                                    uc,
                                    ActivationIdentifier::root("unknown"),
                                    clip,
                                );

                                for key in clip_object.get_keys(&mut activation, true) {
                                    if is_empty_script_created_target && key == on_unload_key {
                                        continue;
                                    }
                                    clip_object.delete(&mut activation, key);
                                }
                            }
                        }

                        // Before the actual SWF is loaded, an initial loading state is entered.
                        MovieLoader::load_initial_loading_swf(mc, uc, &request_url, resolved_url);
                    }

                    Ok(false)
                })?;

            if cancelled_before_start {
                return Ok(());
            }

            // Wait for the request to produce a response before firing onLoadStart.
            // A failed URL lookup reports onLoadError without a preceding onLoadStart.
            let fetch = player.lock().unwrap().fetch(request, FetchReason::LoadSwf);
            let response = match fetch.await {
                Ok(response) => response,
                Err(response) => {
                    let cancelled = player.lock().unwrap().update(|uc| {
                        let Some(loader) = uc.load_manager.get_loader_mut(handle) else {
                            return true;
                        };

                        if loader.cancelled {
                            loader.loader_status = LoaderStatus::Failed;
                            true
                        } else {
                            false
                        }
                    });

                    if cancelled {
                        return Ok(());
                    }

                    let player = player.lock().unwrap();
                    Self::on_error(player, handle, response, true)?;
                    return Ok(());
                }
            };

            let url = response.url().to_string();
            let status = response.status();
            let redirected = response.redirected();

            let cancelled_during_start =
                player.lock().unwrap().update(|uc| -> Result<bool, Error> {
                    MovieLoader::movie_loader_start(handle, uc)?;

                    let cancelled = uc
                        .load_manager
                        .get_loader(handle)
                        .is_some_and(|loader| loader.cancelled);

                    if cancelled && let Some(loader) = uc.load_manager.get_loader_mut(handle) {
                        loader.loader_status = LoaderStatus::Failed;
                    }

                    Ok(cancelled)
                })?;

            if cancelled_during_start {
                return Ok(());
            }

            // Keep onLoadStart before reading the body: response bodies may be streamed.
            let response = match response.body().await {
                Ok(body) => Ok((body, url, status, redirected)),
                Err(error) => Err(ErrorResponse { url, error }),
            };

            let cancelled = player.lock().unwrap().update(|uc| {
                let Some(loader) = uc.load_manager.get_loader_mut(handle) else {
                    return true;
                };

                if loader.cancelled {
                    loader.loader_status = LoaderStatus::Failed;
                    true
                } else {
                    false
                }
            });

            if cancelled {
                return Ok(());
            }
            let player = player.lock().unwrap();
            match response {
                Ok((body, url, status, redirected)) if replacing_root_movie => {
                    Self::on_success_root_movie(
                        player, handle, loader_url, body, url, status, redirected,
                    )?;
                }
                Ok((body, url, status, redirected)) => {
                    Self::on_success(player, handle, loader_url, body, url, status, redirected)?;
                }
                Err(response) => {
                    Self::on_error(player, handle, response, false)?;
                }
            }

            Ok(())
        })
    }

    fn on_success_root_movie(
        mut player: MutexGuard<'_, Player>,
        handle: LoaderHandle,
        loader_url: Option<String>,
        body: Vec<u8>,
        url: String,
        status: u16,
        redirected: bool,
    ) -> Result<(), Error> {
        ContentType::sniff(&body).expect(ContentType::Swf)?;

        let movie = SwfMovieData::from_data(&body, url, loader_url, None)?;
        player.mutate_with_update_context(|uc| {
            // Make a copy of the properties on the root, so we can put them back after replacing it
            let mut root_properties: IndexMap<AvmString, Value> = IndexMap::new();
            if let Some(root) = uc.stage.root_clip()
                && let Some(root_object) = root.object1()
            {
                let mut activation =
                    Activation::from_nothing(uc, ActivationIdentifier::root("unknown"), root);
                for key in root_object.get_keys(&mut activation, true) {
                    let val = root_object
                        .get_stored(key, &mut activation)
                        .unwrap_or(Value::Undefined);
                    root_properties.insert(key, val);
                }
            }

            uc.replace_root_movie(movie);

            if let Some(root_clip) = uc.stage.root_clip()
                && let Some(ml) = uc.load_manager.get_loader_mut(handle)
            {
                // Further AVM1 events are dispatched in relation to the new root.
                // TODO Maybe we could use a MCR here?
                ml.replace_root_movie(root_clip);
            }

            // Add the copied properties back onto the new root
            if !root_properties.is_empty()
                && let Some(root) = uc.stage.root_clip()
                && let Some(clip_object) = root.object1()
            {
                let mut activation =
                    Activation::from_nothing(uc, ActivationIdentifier::root("unknown"), root);
                for (key, val) in root_properties {
                    let _ = clip_object.set(key, val, &mut activation);
                }
            }

            // For some reason, progress event is dispatched twice here.
            MovieLoader::movie_loader_progress(handle, uc, body.len(), body.len(), true)?;
            MovieLoader::movie_loader_progress(handle, uc, body.len(), body.len(), true)?;

            MovieLoader::movie_loader_complete(handle, uc, None, status, redirected)
        })?;
        Ok(())
    }

    fn on_success(
        mut player: MutexGuard<'_, Player>,
        handle: LoaderHandle,
        loader_url: Option<String>,
        body: Vec<u8>,
        url: String,
        status: u16,
        redirected: bool,
    ) -> Result<(), Error> {
        player.mutate_with_update_context(|uc| {
            MovieLoader::movie_loader_data(
                handle,
                uc,
                &body,
                url.to_string(),
                status,
                redirected,
                loader_url,
            )
        })?;
        Ok(())
    }

    fn on_error(
        mut player: MutexGuard<'_, Player>,
        handle: LoaderHandle,
        response: ErrorResponse,
        failed_before_response: bool,
    ) -> Result<(), Error> {
        tracing::error!(
            "Error during movie loading of {:?}: {:?}",
            response.url,
            response.error
        );
        player.update(|uc| -> Result<(), Error> {
            // FIXME - match Flash's error message

            let (status_code, redirected, error_code) = match &response.error {
                Error::HttpNotOk(_, status_code, redirected, _) => (
                    *status_code,
                    *redirected,
                    if *status_code == 404 {
                        "URLNotFound"
                    } else {
                        "LoadNeverCompleted"
                    },
                ),
                Error::FetchError(_) | Error::InvalidDomain(_) if failed_before_response => {
                    (0, false, "URLNotFound")
                }
                _ => (0, false, "LoadNeverCompleted"),
            };
            MovieLoader::movie_loader_error(
                handle,
                uc,
                "Movie loader error",
                error_code,
                status_code,
                redirected,
                response.url,
            )
        })?;
        Ok(())
    }

    pub fn movie_loader_bytes(
        handle: LoaderHandle,
        uc: &mut UpdateContext<'gc>,
        loader_url: String,
        bytes: Vec<u8>,
    ) -> Result<(), Error> {
        let clip = match uc.load_manager.get_loader(handle) {
            Some(Self { target_clip, .. }) => *target_clip,
            None => return Err(Error::Cancelled),
        };

        if let Some(mc) = clip.as_movie_clip() {
            if !mc.movie().is_action_script_3() {
                mc.avm1_unload(uc, true);
            }
            mc.replace_with_movie(uc, None, false, None);
        }

        // We need to generate a URL for `SwfMovie`s that are loaded using
        // `Loader.loadBytes`. In FP, the URL looks like
        // "url-of-loader-swf.swf/[[DYNAMIC]]/2", where the number at the end is
        // a counter that increases every time a SWF loads another SWF using
        // `Loader.loadBytes`. This counter is not reset across new root SWF
        // loads. We don't support this- we just use 1 as the number at the end.
        let id = 1;
        let generated_url = format!("{loader_url}/[[DYNAMIC]]/{id}");

        MovieLoader::movie_loader_data(
            handle,
            uc,
            &bytes,
            generated_url,
            0,
            false,
            Some(loader_url),
        )
    }
}

/// Kick off the root movie load.
///
/// The root movie is special because it determines a few bits of player
/// state, such as the size of the stage and the current frame rate. Ergo,
/// this method should only be called once, by the player that is trying to
/// kick off its root movie load.
pub fn load_root_movie<'gc>(
    uc: &UpdateContext<'gc>,
    request: Request,
    parameters: Vec<(String, String)>,
    on_metadata: Box<dyn FnOnce(&swf::HeaderExt)>,
) -> OwnedFuture<(), Error> {
    let player = uc.player_handle();

    Box::pin(async move {
        let fetch = player.lock().unwrap().fetch(request, FetchReason::LoadSwf);
        let response = fetch.await.map_err(|error| {
            player
                .lock()
                .unwrap()
                .ui()
                .display_root_movie_download_failed_message(false, error.error.to_string());
            error.error
        })?;
        let swf_url = response.url().into_owned();
        let body = response.body().await.inspect_err(|error| {
            player
                .lock()
                .unwrap()
                .ui()
                .display_root_movie_download_failed_message(true, error.to_string());
        })?;

        // The spoofed root movie URL takes precedence over the actual URL.
        let spoofed_or_swf_url = player
            .lock()
            .unwrap()
            .spoofed_url()
            .map(|u| u.to_string())
            .unwrap_or(swf_url);

        let mut movie = SwfMovieData::from_data(&body, spoofed_or_swf_url, None, None)
            .inspect_err(|error| {
                player
                    .lock()
                    .unwrap()
                    .ui()
                    .display_root_movie_download_failed_message(true, error.to_string());
            })?;
        on_metadata(movie.header());
        movie.append_parameters(parameters);
        player.lock().unwrap().mutate_with_update_context(|uc| {
            uc.set_root_movie(movie);
        });
        Ok(())
    })
}

/// Kick off a form data load into an AVM1 object.
///
/// Returns the loader's async process, which you will need to spawn.
pub fn load_form_into_object<'gc>(
    uc: &UpdateContext<'gc>,
    target_object: Object<'gc>,
    target_movie_clip: Option<MovieClip<'gc>>,
    request: Request,
) -> OwnedFuture<(), Error> {
    let player = uc.player_handle();
    let target_object = ObjectHandle::stash(uc, target_object);
    let target_movie_clip =
        target_movie_clip.map(|movie_clip| MovieClipHandle::stash(uc, movie_clip));

    Box::pin(async move {
        let fetch = player.lock().unwrap().fetch(request, FetchReason::Other);

        let response = fetch.await.map_err(|e| e.error)?;
        let response_encoding = response.text_encoding();
        let body = response.body().await?;

        // The MovieClip's AVM1 script object may be replaced while the form data
        // is loading. Apply the response to its current script object. If an
        // unloadMovie operation is still in progress, defer application until its
        // new script object has been published.
        player.lock().unwrap().update(|uc| {
            let original_object = target_object.fetch(uc);

            if let Some(movie_clip_handle) = target_movie_clip.as_ref() {
                let movie_clip = movie_clip_handle.fetch(uc);
                if movie_clip.is_avm1_unload_pending() {
                    apply_form_data_when_clip_is_ready(
                        uc,
                        movie_clip_handle.clone(),
                        target_object.clone(),
                        body.clone(),
                        response_encoding,
                    );
                    return Ok(());
                }

                let that = movie_clip.object1().unwrap_or(original_object);
                apply_form_data_to_object(uc, that, &body, response_encoding)
            } else {
                apply_form_data_to_object(uc, original_object, &body, response_encoding)
            }
        })
    })
}

fn apply_form_data_when_clip_is_ready(
    uc: &mut UpdateContext<'_>,
    movie_clip: MovieClipHandle,
    original_object: ObjectHandle,
    body: Vec<u8>,
    response_encoding: Option<&'static Encoding>,
) {
    let clip = movie_clip.fetch(uc);

    if clip.is_avm1_unload_pending() {
        uc.post_frame_callbacks.push(PostFrameCallback {
            callback: Box::new(move |uc, _| {
                apply_form_data_when_clip_is_ready(
                    uc,
                    movie_clip,
                    original_object,
                    body,
                    response_encoding,
                );
            }),
            data: clip.into(),
        });
        return;
    }

    let that = clip.object1().unwrap_or_else(|| original_object.fetch(uc));
    if let Err(error) = apply_form_data_to_object(uc, that, &body, response_encoding) {
        tracing::error!("Error applying loadVariables data to MovieClip: {error:?}");
    }
}

fn apply_form_data_to_object<'gc>(
    uc: &mut UpdateContext<'gc>,
    that: Object<'gc>,
    body: &[u8],
    response_encoding: Option<&'static Encoding>,
) -> Result<(), Error> {
    let mut activation = Activation::from_stub(uc, ActivationIdentifier::root("[Form Loader]"));

    let utf8_string;
    let utf8_body = if activation.context.system.use_codepage {
        // Determine the encoding.
        let encoding = if let Some(encoding) = response_encoding {
            encoding
        } else {
            let mut encoding_detector = EncodingDetector::new(Iso2022JpDetection::Allow);
            encoding_detector.feed(body, true);
            encoding_detector.guess(None, Utf8Detection::Allow)
        };

        // Convert the text into UTF-8.
        utf8_string = encoding.decode(body).0;
        utf8_string.as_bytes()
    } else if activation.context.root_swf.version() <= 5 {
        utf8_string = WINDOWS_1252.decode(body).0;
        utf8_string.as_bytes()
    } else {
        body
    };

    for (k, v) in form_urlencoded::parse(utf8_body) {
        let k = AvmString::new_utf8(activation.gc(), k);
        let v = AvmString::new_utf8(activation.gc(), v);
        that.set(k, v, &mut activation)?;
    }

    // Fire the onData method and event.
    if let Some(display_object) = that.as_display_object()
        && let Some(movie_clip) = display_object.as_movie_clip()
    {
        activation.context.action_queue.queue_action(
            movie_clip.into(),
            ActionType::Method {
                object: that,
                name: istr!("onData"),
                args: vec![],
            },
            false,
        );
        movie_clip.event_dispatch(activation.context, ClipEvent::Data);
    }

    Ok(())
}

/// Kick off a form data load into an `LoadVars` AVM1 object.
///
/// Returns the loader's async process, which you will need to spawn.
pub fn load_form_into_load_vars<'gc>(
    uc: &UpdateContext<'gc>,
    target_object: Object<'gc>,
    request: Request,
) -> OwnedFuture<(), Error> {
    let player = uc.player_handle();
    let target_object = ObjectHandle::stash(uc, target_object);

    Box::pin(async move {
        let fetch = player.lock().unwrap().fetch(request, FetchReason::Other);
        let response = wait_for_full_response(fetch).await;

        // Fire the load handler.
        player.lock().unwrap().update(|uc| {
            let that = target_object.fetch(uc);

            let mut activation = Activation::from_stub(uc, ActivationIdentifier::root("[Loader]"));

            match response {
                Ok((body, _, status, _)) => {
                    let length = body.len();

                    // Set the properties used by the getBytesTotal and getBytesLoaded methods.
                    that.set(
                        istr!("_bytesTotal"),
                        Value::from_usize_lossy(length),
                        &mut activation,
                    )?;
                    if length > 0 {
                        that.set(
                            istr!("_bytesLoaded"),
                            Value::from_usize_lossy(length),
                            &mut activation,
                        )?;
                    }

                    let _ = that.call_method(
                        istr!("onHTTPStatus"),
                        &[status.into()],
                        &mut activation,
                        ExecutionReason::Special,
                    );

                    // Fire the onData method with the loaded string.
                    // If the loaded data is an empty string, the load is considered unsuccessful.
                    let value_data = if length == 0 {
                        Value::Undefined
                    } else {
                        AvmString::new_utf8(activation.gc(), UTF_8.decode(&body).0).into()
                    };
                    let _ = that.call_method(
                        istr!("onData"),
                        &[value_data],
                        &mut activation,
                        ExecutionReason::Special,
                    );
                }
                Err(response) => {
                    tracing::error!(
                        "Error during LoadVars load of {:?}: {:?}",
                        response.url,
                        response.error
                    );

                    let status_code = if let Error::HttpNotOk(_, status_code, _, _) = response.error
                    {
                        status_code
                    } else {
                        0
                    };

                    let _ = that.call_method(
                        istr!("onHTTPStatus"),
                        &[status_code.into()],
                        &mut activation,
                        ExecutionReason::Special,
                    );

                    // Fire the onData method with no data to indicate an unsuccessful load.
                    let _ = that.call_method(
                        istr!("onData"),
                        &[Value::Undefined],
                        &mut activation,
                        ExecutionReason::Special,
                    );
                }
            }

            Ok(())
        })
    })
}

/// Kick off an AVM1 StyleSheet load.
///
/// Returns the loader's async process, which you will need to spawn.
pub fn load_stylesheet<'gc>(
    uc: &UpdateContext<'gc>,
    target_object: Object<'gc>,
    request: Request,
) -> OwnedFuture<(), Error> {
    let player = uc.player_handle();
    let target_object = ObjectHandle::stash(uc, target_object);

    Box::pin(async move {
        let fetch = player.lock().unwrap().fetch(request, FetchReason::Other);
        let response = wait_for_full_response(fetch).await;

        // Fire the load handler.
        player.lock().unwrap().update(|uc| {
            let that = target_object.fetch(uc);

            let mut activation = Activation::from_stub(uc, ActivationIdentifier::root("[Loader]"));

            match response {
                Ok((body, _, _, _)) => {
                    // Fire the parse & onLoad methods with the loaded string.
                    let css = AvmString::new_utf8(activation.gc(), UTF_8.decode(&body).0);
                    let success = that
                        .call_method(
                            istr!("parse"),
                            &[css.into()],
                            &mut activation,
                            ExecutionReason::Special,
                        )
                        .unwrap_or(Value::Bool(false));
                    let _ = that.call_method(
                        istr!("onLoad"),
                        &[success],
                        &mut activation,
                        ExecutionReason::Special,
                    );
                }
                Err(response) => {
                    tracing::error!(
                        "Error during AVM1 stylesheet load of {:?}: {:?}",
                        response.url,
                        response.error
                    );

                    let _ = that.call_method(
                        istr!("onLoad"),
                        &[Value::Bool(false)],
                        &mut activation,
                        ExecutionReason::Special,
                    );
                }
            }

            Ok(())
        })
    })
}

/// Kick off a data load into a `URLLoader`, updating
/// its `data` property when the load completes.
///
/// Returns the loader's async process, which you will need to spawn.
pub fn load_data_into_url_loader<'gc>(
    uc: &UpdateContext<'gc>,
    target: Avm2ScriptObject<'gc>,
    request: Request,
) -> OwnedFuture<(), Error> {
    let player = uc.player_handle();
    let target = Avm2ScriptObjectHandle::stash(uc, target);

    Box::pin(async move {
        let fetch = player
            .lock()
            .unwrap()
            .fetch(request, FetchReason::UrlLoader);
        let response = wait_for_full_response(fetch).await;

        player.lock().unwrap().update(|uc| {
            let target = Avm2Object::from(target.fetch(uc));

            let mut activation = Avm2Activation::from_nothing(uc);

            fn set_data<'a, 'gc: 'a>(
                body: Vec<u8>,
                activation: &mut Avm2Activation<'a, 'gc>,
                target: Avm2Object<'gc>,
            ) {
                use crate::avm2::globals::slots::flash_net_url_loader as url_loader_slots;

                let body_len = Avm2Value::from_usize_lossy(body.len());

                // TODO - update these as the download progresses
                target
                    .set_slot(url_loader_slots::BYTES_LOADED, body_len, activation)
                    .unwrap();
                target
                    .set_slot(url_loader_slots::BYTES_TOTAL, body_len, activation)
                    .unwrap();

                let data_format = target
                    .get_slot(url_loader_slots::DATA_FORMAT)
                    .coerce_to_string(activation)
                    .expect("The dataFormat field is typed String");

                let data_object = if &data_format == b"binary" {
                    let storage = ByteArrayStorage::from_vec(activation.context, body);
                    let bytearray = ByteArrayObject::from_storage(activation.context, storage);

                    Some(bytearray.into())
                } else if &data_format == b"variables" {
                    if body.is_empty() {
                        None
                    } else {
                        let string_value = strip_bom(activation, &body);

                        activation
                            .avm2()
                            .classes()
                            .urlvariables
                            .construct(activation, &[string_value.into()])
                            .ok()
                    }
                } else {
                    if &data_format != b"text" {
                        tracing::warn!("Invalid URLLoaderDataFormat: {}", data_format);
                    }

                    Some(strip_bom(activation, &body).into())
                };

                if let Some(data_object) = data_object {
                    target
                        .set_slot(url_loader_slots::DATA, data_object, activation)
                        .unwrap();
                }
            }

            match response {
                Ok((body, _, status, redirected)) => {
                    let total_len = body.len();

                    // FIXME - the "open" event should be fired earlier, just before
                    // we start to fetch the data.
                    // However, the "open" event should not be fired if an IO error
                    // occurs opening the connection (e.g. if a file does not exist on disk).
                    // We currently have no way of detecting this, so we settle for firing
                    // the event after the entire fetch is complete. This causes there
                    // to a longer delay between the initial load triggered by the script
                    // and the "load" event firing, but it ensures that we match
                    // the Flash behavior w.r.t when an event is fired vs not fired.
                    let open_evt = Avm2EventObject::bare_default_event(activation.context, "open");
                    Avm2::dispatch_event(activation.context, open_evt, target);
                    set_data(body, &mut activation, target);

                    // FIXME - we should fire "progress" events as we receive data, not
                    // just at the end
                    let progress_evt = Avm2EventObject::progress_event(
                        &mut activation,
                        "progress",
                        total_len,
                        total_len,
                    );

                    Avm2::dispatch_event(activation.context, progress_evt, target);

                    let http_status_evt =
                        Avm2EventObject::http_status_event(&mut activation, status, redirected);

                    Avm2::dispatch_event(activation.context, http_status_evt, target);

                    let complete_evt =
                        Avm2EventObject::bare_default_event(activation.context, "complete");
                    Avm2::dispatch_event(uc, complete_evt, target);
                }
                Err(response) => {
                    tracing::error!(
                        "Error during URLLoader load of {:?}: {:?}",
                        response.url,
                        response.error
                    );

                    // Testing with Flash shoes that the 'data' property is cleared
                    // when an error occurs

                    set_data(Vec::new(), &mut activation, target);

                    let (status_code, redirected) =
                        if let Error::HttpNotOk(_, status_code, redirected, _) = response.error {
                            (status_code, redirected)
                        } else {
                            (0, false)
                        };
                    let http_status_evt = Avm2EventObject::http_status_event(
                        &mut activation,
                        status_code,
                        redirected,
                    );

                    Avm2::dispatch_event(activation.context, http_status_evt, target);

                    // FIXME - Match the exact error message generated by Flash
                    let io_error_evt = Avm2EventObject::io_error_event(
                        &mut activation,
                        "Error #2032: Stream Error",
                        2032,
                    );

                    Avm2::dispatch_event(uc, io_error_evt, target);
                }
            }

            Ok(())
        })
    })
}

/// Kick off an AVM1 audio load.
///
/// Returns the loader's async process, which you will need to spawn.
pub fn load_sound_avm1<'gc>(
    uc: &UpdateContext<'gc>,
    sound_object: Object<'gc>,
    request: Request,
    load_id: u32,
) -> OwnedFuture<(), Error> {
    let player = uc.player_handle();
    let sound_object = ObjectHandle::stash(uc, sound_object);

    Box::pin(async move {
        let fetch = player.lock().unwrap().fetch(request, FetchReason::Other);
        let response = wait_for_full_response(fetch).await;

        // Fire the load handler.
        player
            .lock()
            .unwrap()
            .update(|uc| load_sound_avm1_data(uc, sound_object, response, load_id))
    })
}

/// Kick off a synchronous AVM1 audio load.
/// This will block execution until the sound has been loaded.
#[cfg(not(target_family = "wasm"))]
pub fn load_sound_avm1_blocking<'gc>(
    uc: &mut UpdateContext<'gc>,
    sound_object: Object<'gc>,
    request: Request,
    load_id: u32,
) -> Result<(), Error> {
    let sound_object = ObjectHandle::stash(uc, sound_object);

    let fetch = uc.navigator.fetch(request);
    let response = futures::executor::block_on(wait_for_full_response(fetch));

    load_sound_avm1_data(uc, sound_object, response, load_id)
}

fn load_sound_avm1_data(
    uc: &mut UpdateContext,
    sound_object: ObjectHandle,
    response: Result<(Vec<u8>, String, u16, bool), ErrorResponse>,
    load_id: u32,
) -> Result<(), Error> {
    let sound_object = sound_object.fetch(uc);

    let NativeObject::Sound(sound) = sound_object.native() else {
        panic!("NativeObject must be Sound");
    };

    let mut activation = Activation::from_stub(uc, ActivationIdentifier::root("[Loader]"));

    let external = sound
        .external()
        .expect("Loaded sound should have external sound data");

    // If the load_id has changed, then it means loadSound() was called again
    // before this load completed, so we need to stop here.
    if external.load_id() != load_id {
        return Ok(());
    }

    let success = response
        .map_err(|e| e.error)
        .and_then(|(body, _, _, _)| {
            let handle = activation.context.audio.register_mp3(&body)?;
            sound.set_sound(&mut activation, sound_object, Some(handle));
            sound.set_duration(Some(0));
            sound.load_id3(&mut activation, sound_object, &body)?;
            let duration = activation
                .context
                .audio
                .get_sound_duration(handle)
                .map(|d| d.as_millis().round() as u32);
            sound.set_duration(duration);
            Ok(())
        })
        .is_ok();

    external.set_is_loading(false);

    let _ = sound_object.call_method(
        istr!("onLoad"),
        &[success.into()],
        &mut activation,
        ExecutionReason::Special,
    );

    // Streaming sounds should auto-play,
    // unless stop() has been called before it finished loading.
    if external.will_autoplay() {
        crate::avm1::start_sound(&mut activation, sound_object, &[])?;
    }

    Ok(())
}

/// Kick off an AVM2 audio load.
///
/// Returns the loader's async process, which you will need to spawn.
pub fn load_sound_avm2<'gc>(
    uc: &UpdateContext<'gc>,
    sound: SoundObject<'gc>,
    request: Request,
) -> OwnedFuture<(), Error> {
    let player = uc.player_handle();
    let sound = SoundObjectHandle::stash(uc, sound);

    Box::pin(async move {
        let fetch = player.lock().unwrap().fetch(request, FetchReason::Other);
        let response = wait_for_full_response(fetch).await;

        player.lock().unwrap().update(|uc| {
            let sound = sound.fetch(uc);
            let sound_object = Avm2Object::from(sound);

            if sound.loading_state() == SoundLoadingState::Loaded {
                // Sound has already been loaded.
                return Ok(());
            }

            match response {
                Ok((body, _, _, _)) => {
                    let handle = uc.audio.register_mp3(&body)?;
                    sound.set_sound(uc, handle);

                    let total_len = body.len();

                    // FIXME - the "open" event should be fired earlier, and not fired in case of ioerror.
                    let mut activation = Avm2Activation::from_nothing(uc);
                    let open_evt = Avm2EventObject::bare_default_event(activation.context, "open");
                    Avm2::dispatch_event(activation.context, open_evt, sound_object);

                    // FIXME - As in load_url_loader, we should fire "progress" events as we receive data,
                    // not just at the end
                    let progress_evt = Avm2EventObject::progress_event(
                        &mut activation,
                        "progress",
                        total_len,
                        total_len,
                    );

                    Avm2::dispatch_event(activation.context, progress_evt, sound_object);

                    sound.read_and_call_id3_event(&mut activation, body.as_slice());

                    let complete_evt =
                        Avm2EventObject::bare_default_event(activation.context, "complete");
                    Avm2::dispatch_event(activation.context, complete_evt, sound_object);
                }
                Err(response) => {
                    tracing::error!(
                        "Error during AVM2 sound load of {:?}: {:?}",
                        response.url,
                        response.error
                    );

                    let mut activation = Avm2Activation::from_nothing(uc);

                    // FIXME: Match the exact error message generated by Flash.
                    let io_error_evt = Avm2EventObject::io_error_event(
                        &mut activation,
                        "Error #2032: Stream Error",
                        2032,
                    );

                    Avm2::dispatch_event(uc, io_error_evt, sound_object);
                }
            }

            Ok(())
        })
    })
}

/// Buffer video or audio into a NetStream.
pub fn load_netstream<'gc>(
    uc: &UpdateContext<'gc>,
    stream: NetStream<'gc>,
    request: Request,
) -> OwnedFuture<(), Error> {
    let player = uc.player_handle();
    let stream = NetStreamHandle::stash(uc, stream);

    Box::pin(async move {
        let fetch = player.lock().unwrap().fetch(request, FetchReason::Other);
        match fetch.await {
            Ok(mut response) => {
                let expected_length = response.expected_length();

                player.lock().unwrap().update(|uc| -> Result<(), Error> {
                    let stream = stream.fetch(uc);
                    if let Ok(Some(len)) = expected_length {
                        stream.set_expected_length(len as usize);
                    }

                    Ok(())
                })?;

                loop {
                    let chunk = response.next_chunk().await;
                    let is_end = matches!(chunk, Ok(None));
                    player.lock().unwrap().update(|uc| -> Result<(), Error> {
                        let stream = stream.fetch(uc);

                        match chunk {
                            Ok(Some(mut data)) => stream.load_buffer(uc, &mut data),
                            Ok(None) => stream.finish_buffer(),
                            Err(err) => stream.report_error(err),
                        }
                        Ok(())
                    })?;

                    if is_end {
                        break;
                    }
                }

                Ok(())
            }
            Err(response) => {
                tracing::error!(
                    "Error during netstream load of {:?}: {:?}",
                    response.url,
                    response.error
                );

                player.lock().unwrap().update(|uc| {
                    let stream = stream.fetch(uc);

                    stream.report_error(response.error);
                    Ok(())
                })
            }
        }
    })
}

impl<'gc> MovieLoader<'gc> {
    /// Report a movie loader start event to script code.
    fn movie_loader_start(handle: LoaderHandle, uc: &mut UpdateContext<'gc>) -> Result<(), Error> {
        let (clip, vm_data) = match uc.load_manager.get_loader(handle) {
            Some(Self {
                target_clip,
                vm_data,
                ..
            }) => (*target_clip, *vm_data),
            None => return Err(Error::Cancelled),
        };

        if let Some(loader) = uc.load_manager.get_loader_mut(handle) {
            // Track that onLoadStart began. The deferred unload can still cancel
            // the load if its response has not been processed when that unload runs.
            loader.load_start_dispatched = true;
            loader.callback_phase = if matches!(vm_data, MovieLoaderVMData::Avm1 { .. }) {
                Avm1LoaderCallbackPhase::LoadStart
            } else {
                Avm1LoaderCallbackPhase::None
            };
        }

        match vm_data {
            MovieLoaderVMData::Avm1 {
                broadcaster,
                base_clip,
            } => {
                if let Some(broadcaster) = broadcaster {
                    Avm1::run_stack_frame_for_method(
                        base_clip,
                        broadcaster,
                        istr!(uc, "broadcastMessage"),
                        &[istr!(uc, "onLoadStart").into(), clip.object1_or_undef()],
                        false,
                        uc,
                    );
                }
            }
            MovieLoaderVMData::Avm2 { loader_info, .. } => {
                let activation = Avm2Activation::from_nothing(uc);

                let open_evt = Avm2EventObject::bare_default_event(activation.context, "open");
                Avm2::dispatch_event(uc, open_evt, loader_info.into());
            }
        }

        if let Some(loader) = uc.load_manager.get_loader_mut(handle) {
            loader.callback_phase = Avm1LoaderCallbackPhase::None;
        }

        Ok(())
    }

    /// Load data into a movie loader.
    fn movie_loader_data(
        handle: LoaderHandle,
        uc: &mut UpdateContext<'gc>,
        data: &[u8],
        url: String,
        status: u16,
        redirected: bool,
        loader_url: Option<String>,
    ) -> Result<(), Error> {
        let sniffed_type = ContentType::sniff(data);
        let length = data.len();

        if sniffed_type == ContentType::Unknown
            && let Ok(data) = extract_swz(data)
        {
            return Self::movie_loader_data(handle, uc, &data, url, status, redirected, loader_url);
        }
        let (clip, vm_data) = match uc.load_manager.get_loader(handle) {
            Some(Self {
                target_clip,
                vm_data,
                ..
            }) => (*target_clip, *vm_data),
            None => return Err(Error::Cancelled),
        };

        let load_bytes_info = vm_data.load_bytes_info();

        let from_bytes = load_bytes_info.is_some();

        let network_load = !from_bytes
            && (url.starts_with("http://")
                || url.starts_with("https://")
                || matches!(
                    vm_data,
                    MovieLoaderVMData::Avm1 { base_clip, .. }
                        if base_clip.movie().header().use_network_sandbox()
                ));
        if let Some(loader) = uc.load_manager.get_loader_mut(handle) {
            loader.network_load = network_load;
        }

        if uc.load_manager.load_cancelled_avm1(handle) {
            tracing::warn!("movie_loader_data: Target clip was already avm1_removed");
            return Ok(());
        }

        let domain = if let MovieLoaderVMData::Avm2 {
            context,
            default_domain,
            ..
        } = vm_data
        {
            use crate::avm2::globals::slots::flash_system_loader_context as loader_context_slots;

            context
                .map(|o| o.get_slot(loader_context_slots::APPLICATION_DOMAIN))
                .and_then(|v| v.as_object())
                .and_then(|o| o.as_application_domain())
                .unwrap_or_else(|| {
                    let parent_domain = default_domain;
                    Avm2Domain::movie_domain(uc, parent_domain)
                })
        } else {
            // This is necessary when the MovieLoaderData is AVM1,
            // but loaded an AVM2 SWF (mixed AVM).
            uc.avm2.stage_domain()
        };

        let movie = match sniffed_type {
            ContentType::Swf => {
                let mut movie = SwfMovieData::from_data(
                    data,
                    url.clone(),
                    loader_url.clone(),
                    load_bytes_info,
                )?;

                if matches!(vm_data, MovieLoaderVMData::Avm1 { .. }) {
                    // If AVM1 loads a SWF, that SWF is always interpreted as
                    // AVM1, regardless of what it declares in its header.
                    movie.set_force_avm1();
                }

                movie
            }
            ContentType::Gif | ContentType::Jpeg | ContentType::JpegXr | ContentType::Png => {
                let (width, height) =
                    ruffle_render::utils::decode_define_bits_jpeg_dimensions(data)
                        .unwrap_or((0, 0));
                SwfMovieData::from_loaded_image(url.clone(), from_bytes, length, width, height)
            }
            ContentType::Unknown => SwfMovieData::error_movie(url.clone()),
        };
        let movie = SwfMovie::new(uc.gc(), movie);

        match uc.load_manager.get_loader_mut(handle) {
            Some(Self {
                movie: old,
                loader_status,
                ..
            }) => {
                *loader_status = LoaderStatus::Parsing;
                *old = Some(movie)
            }
            _ => unreachable!(),
        };

        if let MovieLoaderVMData::Avm2 { loader_info, .. } = vm_data {
            loader_info.set_content_type(sniffed_type);

            let fake_movie = SwfMovie::new(
                uc.gc(),
                SwfMovieData::fake_with_compressed_len(
                    uc.root_swf.version(),
                    loader_url.clone(),
                    data.len(),
                ),
            );

            // Expose 'bytesTotal' (via the fake movie) during the first 'progress' event,
            // but nothing else (in particular, the `parameters` and `url` properties are not set
            // to their real values)
            loader_info.set_loader_stream(
                LoaderStream::NotYetLoaded(fake_movie, Some(clip), false),
                uc.gc(),
            );

            // Flash always fires an initial 'progress' event with
            // bytesLoaded=0 and bytesTotal set to the proper value.
            // This only seems to happen for an AVM2 event handler
            MovieLoader::movie_loader_progress(handle, uc, 0, length, false)?;

            // Update the LoaderStream - we now have a real SWF movie and a real target clip
            // This is intentionally set *after* the first 'progress' event, to match Flash's behavior
            // (`LoaderInfo.parameters` is always empty during the first 'progress' event)
            loader_info.set_loader_stream(
                LoaderStream::NotYetLoaded(movie, Some(clip), false),
                uc.gc(),
            );
        }

        match sniffed_type {
            ContentType::Swf => {
                let library = uc.library.library_for_movie_mut(movie);

                library.set_avm2_domain(domain);

                if let Some(mc) = clip.as_movie_clip() {
                    let loader_info = if let MovieLoaderVMData::Avm2 { loader_info, .. } = vm_data {
                        Some(loader_info)
                    } else {
                        None
                    };

                    // Store our downloaded `SwfMovie` into our target `MovieClip`,
                    // and initialize it.

                    mc.replace_with_movie(uc, Some(movie), true, loader_info);

                    // Update the MovieClip's script object prototype to match the new movie's version.
                    // This is needed because the level clip may have been created by a loader with
                    // a different SWF version, and its script object was set up with the wrong prototype.
                    if !movie.is_action_script_3()
                        && let Some(object) = mc.object1()
                    {
                        let id = ActivationIdentifier::root("[Resolve]");
                        let activation = Activation::from_nothing(uc, id, mc.into());
                        let new_proto = activation.resolve_prototype([istr!("MovieClip")]);

                        if let Some(new_proto) = new_proto {
                            object.define_value(
                                activation.gc(),
                                istr!("__proto__"),
                                new_proto,
                                Attribute::DONT_ENUM | Attribute::DONT_DELETE,
                            );
                        }
                    }

                    // Loaded movies are considered to be timeline-instantiated
                    mc.set_instantiated_by_timeline(true);

                    if matches!(vm_data, MovieLoaderVMData::Avm2 { .. })
                        && !movie.is_action_script_3()
                    {
                        // When an AVM2 movie loads an AVM1 movie, we need to call `post_instantiation` here.
                        mc.post_instantiation(uc, None, Instantiator::Movie, false);

                        mc.set_depth(LOADER_INSERTED_AVM1_DEPTH);

                        // We also need to create its AVM2-side object, the `AVM1Movie`.
                        mc.set_avm1movie(uc);
                    }

                    if from_bytes {
                        mc.preload(uc, &mut ExecutionLimit::none());
                        MovieLoader::movie_loader_progress(
                            handle,
                            uc,
                            mc.compressed_loaded_bytes() as usize,
                            mc.compressed_total_bytes() as usize,
                            true,
                        )?;
                        uc.post_frame_callbacks.push(PostFrameCallback {
                            callback: Box::new(move |uc, dobj: DisplayObject<'_>| {
                                if let Err(e) =
                                    MovieLoader::movie_loader_complete(handle, uc, Some(dobj), 0, false)
                                {
                                    tracing::error!("Error finishing loading of Loader.loadBytes movie {dobj:?}: {e:?}");
                                }
                            }),
                            data: clip,
                        });
                    }
                }

                // NOTE: Certain tests specifically expect small files to preload immediately
                if !from_bytes {
                    MovieLoader::preload_tick(
                        handle,
                        uc,
                        &mut ExecutionLimit::with_max_ops_and_time(10000, Duration::from_millis(1)),
                        status,
                        redirected,
                    )?;
                };

                return Ok(());
            }
            ContentType::Gif | ContentType::Jpeg | ContentType::JpegXr | ContentType::Png => {
                let mut activation = Avm2Activation::from_nothing(uc);

                let library = activation.context.library.library_for_movie_mut(movie);

                library.set_avm2_domain(domain);

                // This will construct AVM2-side objects even under AVM1, but it doesn't matter,
                // since Bitmap and BitmapData never have AVM1-side objects.
                let bitmap = ruffle_render::utils::decode_define_bits_jpeg(data, None, None)?;

                let transparency = bitmap.format().supports_transparency();
                let bitmapdata = BitmapData::new_with_pixels(
                    activation.gc(),
                    bitmap.width(),
                    bitmap.height(),
                    transparency,
                    bitmap.as_colors().map(Color::from).collect(),
                );

                let bitmapdata_avm2 =
                    BitmapDataObject::from_bitmap_data(activation.context, bitmapdata);

                let bitmap_avm2 = activation
                    .avm2()
                    .classes()
                    .bitmap
                    .construct(&mut activation, &[bitmapdata_avm2.into()])
                    .unwrap()
                    .as_object()
                    .unwrap();

                let bitmap_dobj = bitmap_avm2.as_display_object().unwrap();

                if let MovieLoaderVMData::Avm2 { loader_info, .. } = vm_data {
                    // A loaded image is its own AVM2 root, even when detached.
                    bitmap_dobj.set_is_root(true);
                    bitmap_dobj
                        .as_bitmap()
                        .expect("Bitmap constructor must create a Bitmap")
                        .set_loader_info(activation.gc(), loader_info);

                    let fake_movie = SwfMovie::new(
                        activation.gc(),
                        SwfMovieData::fake_with_compressed_len(
                            activation.context.root_swf.version(),
                            loader_url.clone(),
                            data.len(),
                        ),
                    );

                    loader_info.set_loader_stream(
                        LoaderStream::NotYetLoaded(fake_movie, Some(bitmap_dobj), false),
                        activation.gc(),
                    );
                }

                MovieLoader::movie_loader_progress(
                    handle,
                    activation.context,
                    length,
                    length,
                    true,
                )?;

                if let MovieLoaderVMData::Avm2 { loader_info, .. } = vm_data {
                    let fake_movie = SwfMovie::new(
                        activation.gc(),
                        SwfMovieData::fake_with_compressed_data(
                            activation.context.root_swf.version(),
                            loader_url,
                            data.to_vec(),
                        ),
                    );

                    loader_info.set_loader_stream(
                        LoaderStream::NotYetLoaded(fake_movie, Some(bitmap_dobj), false),
                        activation.gc(),
                    );
                }

                if from_bytes {
                    // Note - flash player seems to delay this for *two* frames for some reason
                    uc.post_frame_callbacks.push(PostFrameCallback {
                        callback: Box::new(move |uc, bitmap_obj| {
                            uc.post_frame_callbacks.push(PostFrameCallback {
                                callback: Box::new(move |uc, bitmap_obj| {
                                    if let Err(e) = MovieLoader::movie_loader_complete(
                                        handle,
                                        uc,
                                        Some(bitmap_obj),
                                        status,
                                        redirected,
                                    ) {
                                        tracing::error!("Error finishing loading of Loader.loadBytes image {bitmap_obj:?}: {e:?}");
                                    }
                                }),
                                data: bitmap_obj,
                            })
                        }),
                        data: bitmap_dobj,
                    });
                } else {
                    MovieLoader::movie_loader_complete(
                        handle,
                        activation.context,
                        Some(bitmap_dobj),
                        status,
                        redirected,
                    )?;
                }
            }
            ContentType::Unknown => {
                match vm_data {
                    MovieLoaderVMData::Avm1 { .. } => {
                        // If the file is no valid supported file, the MovieClip enters the error state
                        if let Some(mc) = clip.as_movie_clip() {
                            MovieLoader::load_error_swf(mc, uc, url);
                        }

                        // Network MovieClipLoader requests report an initial
                        // non-terminal progress callback and a final terminal one
                        // for unsupported content, even though it has no loaded bytes.
                        let is_network_mcl =
                            uc.load_manager.get_loader(handle).is_some_and(|loader| {
                                loader.network_load
                                    && matches!(
                                        loader.vm_data,
                                        MovieLoaderVMData::Avm1 {
                                            broadcaster: Some(_),
                                            ..
                                        }
                                    )
                            });
                        if is_network_mcl {
                            MovieLoader::movie_loader_progress(handle, uc, 0, 0, false)?;
                        }
                        MovieLoader::movie_loader_progress(handle, uc, 0, 0, true)?;
                        MovieLoader::movie_loader_complete(handle, uc, None, status, redirected)?;
                    }
                    MovieLoaderVMData::Avm2 { loader_info, .. } => {
                        let fake_movie = SwfMovie::new(
                            uc.gc(),
                            SwfMovieData::fake_with_compressed_len(
                                uc.root_swf.version(),
                                loader_url,
                                data.len(),
                            ),
                        );

                        loader_info.set_errored(true);

                        loader_info.set_loader_stream(
                            LoaderStream::NotYetLoaded(fake_movie, None, false),
                            uc.gc(),
                        );

                        MovieLoader::movie_loader_progress(handle, uc, length, length, false)?;
                        let mut error = "Error #2124: Loaded file is an unknown type.".to_string();
                        if !from_bytes {
                            error += &format!(" URL: {url}");
                        }

                        MovieLoader::movie_loader_error(
                            handle,
                            uc,
                            &error,
                            "LoadNeverCompleted",
                            status,
                            redirected,
                            url,
                        )?;
                    }
                }
            }
        }

        //TODO: content sniffing errors need to be reported somehow
        Ok(())
    }

    /// Report a movie loader progress event to script code.
    ///
    /// The current and total length are always reported as compressed lengths.
    fn movie_loader_progress(
        handle: LoaderHandle,
        uc: &mut UpdateContext<'gc>,
        cur_len: usize,
        total_len: usize,
        is_terminal: bool,
    ) -> Result<(), Error> {
        let (target_clip, vm_data) = match uc.load_manager.get_loader(handle) {
            Some(Self {
                target_clip,
                vm_data,
                ..
            }) => (*target_clip, *vm_data),
            None => return Err(Error::Cancelled),
        };

        if let Some(loader) = uc.load_manager.get_loader_mut(handle) {
            loader.has_reported_progress = true;
        }

        match vm_data {
            MovieLoaderVMData::Avm1 {
                broadcaster,
                base_clip,
            } => {
                if let Some(broadcaster) = broadcaster {
                    if let Some(loader) = uc.load_manager.get_loader_mut(handle) {
                        loader.callback_phase =
                            Avm1LoaderCallbackPhase::LoadProgress { is_terminal };
                    }

                    Avm1::run_stack_frame_for_method(
                        base_clip,
                        broadcaster,
                        istr!(uc, "broadcastMessage"),
                        &[
                            istr!(uc, "onLoadProgress").into(),
                            target_clip.object1_or_undef(),
                            Value::from_usize_lossy(cur_len),
                            Value::from_usize_lossy(total_len),
                        ],
                        false,
                        uc,
                    );

                    if let Some(loader) = uc.load_manager.get_loader_mut(handle) {
                        loader.callback_phase = Avm1LoaderCallbackPhase::None;
                    }
                }
            }
            MovieLoaderVMData::Avm2 { loader_info, .. } => {
                let mut activation = Avm2Activation::from_nothing(uc);

                let progress_evt = Avm2EventObject::progress_event(
                    &mut activation,
                    "progress",
                    cur_len,
                    total_len,
                );

                Avm2::dispatch_event(uc, progress_evt, loader_info.into());
            }
        }

        Ok(())
    }

    /// Report a movie loader completion to script code.
    fn movie_loader_complete(
        handle: LoaderHandle,
        uc: &mut UpdateContext<'gc>,
        dobj: Option<DisplayObject<'gc>>,
        status: u16,
        redirected: bool,
    ) -> Result<(), Error> {
        let (target_clip, vm_data, movie) = match uc.load_manager.get_loader(handle) {
            Some(Self {
                target_clip,
                movie,
                vm_data,
                ..
            }) => (*target_clip, *vm_data, *movie),
            None => return Err(Error::Cancelled),
        };

        let loader_info = if let MovieLoaderVMData::Avm2 { loader_info, .. } = vm_data {
            Some(loader_info)
        } else {
            None
        };

        if let Some(loader_info) = loader_info {
            // Store the real movie into the `LoaderStream`, so that
            // 'bytesTotal' starts returning the correct value
            // (we previously had a fake empty SwfMovie).
            // However, we still use `LoaderStream::NotYetLoaded`, since
            // the actual MovieClip display object has not run its first
            // frame yet.
            loader_info.set_loader_stream(
                LoaderStream::NotYetLoaded(movie.unwrap(), Some(dobj.unwrap()), false),
                uc.gc(),
            );
        }

        if let Some(mc) = dobj.and_then(|dobj| dobj.as_movie_clip()) {
            // We call these methods after we initialize the `LoaderInfo`, but before
            // we add the loaded clip as a child. The frame constructor should see
            // 'this.parent == null' and 'this.stage == null'
            mc.post_instantiation(uc, None, Instantiator::Movie, false);

            if mc.movie().is_action_script_3() {
                mc.enter_frame(uc);
                mc.construct_frame(uc);
            }

            // Movie clips created from ActionScript (including from a Loader) skip the next enterFrame,
            // and consequently are observed to have their currentFrame lag one
            // frame behind objects placed by the timeline (even if they were
            // both placed in the same frame to begin with).
            mc.base().set_skip_next_enter_frame(true);

            let movie = movie.unwrap();
            let flashvars = movie.parameters();

            if let Some(object) = mc.object1() {
                for (key, value) in flashvars {
                    object.define_value(
                        uc.gc(),
                        AvmString::new_utf8(uc.gc(), key),
                        AvmString::new_utf8(uc.gc(), value).into(),
                        Attribute::empty(),
                    );
                }
            }
        }

        if let MovieLoaderVMData::Avm2 { loader_info, .. } = vm_data {
            let dobj = dobj.unwrap();

            let mut loader = loader_info
                .loader()
                .expect("Loader should be Some")
                .display_object()
                .as_container()
                .unwrap();

            // If the AS3 constructor for the movie clip threw an error, Flash
            // doesn't add the movie clip to the loader, and doesn't expose
            // properties of the loaded child (doesn't call its equivalent of
            // `set_expose_content`).
            let constructor_errored = dobj
                .as_movie_clip()
                .is_some_and(|m| m.avm2_constructor_failed());

            if !constructor_errored {
                // This isn't completely correct - the 'large_preload' test observes
                // the child being set after an 'enterFrame' call. However, our
                // current logic should hopefully be good enough.
                avm2_stub_method_context!(
                    uc,
                    "flash.display.Loader",
                    "load",
                    "addChild at the correct time"
                );

                loader_info.set_expose_content();

                // Note that we do *not* use the 'addChild' method here:
                // Per the flash docs, our implementation always throws
                // an 'unsupported' error. Also, the AVM2 side of our movie
                // clip does not yet exist. Any children added inside the movie
                // frame constructor will see an 'added' event immediately, and
                // an 'addedToStage' event *after* the constructor finishes
                // when we add the movie as a child of the loader.
                loader.insert_at_index(uc, dobj, 0);

                if !movie.unwrap().is_action_script_3() {
                    loader.insert_child_into_depth_list(uc, LOADER_INSERTED_AVM1_DEPTH, dobj);
                }
            }
        } else if let Some(dobj) = dobj {
            // This is a load of an image into AVM1 - add it as a child of the target clip.
            if dobj.as_movie_clip().is_none() {
                let mc = target_clip.as_movie_clip().unwrap();
                mc.replace_with_movie(uc, Some(movie.unwrap()), true, None);
                mc.replace_at_depth(uc, dobj, 1);

                // This sets the MovieClip image state correctly.
                mc.set_current_frame(1);
                mc.set_cur_preload_frame(2);
            }
        }

        match vm_data {
            MovieLoaderVMData::Avm1 {
                broadcaster,
                base_clip,
            } => {
                if let Some(broadcaster) = broadcaster {
                    Avm1::run_stack_frame_for_method(
                        base_clip,
                        broadcaster,
                        istr!(uc, "broadcastMessage"),
                        &[
                            istr!(uc, "onLoadComplete").into(),
                            target_clip.object1_or_undef(),
                            status.into(),
                        ],
                        false,
                        uc,
                    );
                }
            }
            // This is fired after we process the movie's first frame,
            // in `MovieClip.on_exit_frame`
            MovieLoaderVMData::Avm2 { loader_info, .. } => {
                let current_movie = loader_info.loader_stream().movie();

                loader_info
                    .set_loader_stream(LoaderStream::Swf(current_movie, dobj.unwrap()), uc.gc());

                if let Some(dobj) = dobj
                    && dobj.as_movie_clip().is_none()
                {
                    loader_info.fire_init_and_complete_events(uc, status, redirected);
                }
            }
        }

        let deferred_progress_unload = {
            let loader = uc.load_manager.get_loader_mut(handle).unwrap();
            loader.loader_status = LoaderStatus::Succeeded;
            match loader.avm1_unload_request {
                Avm1LoaderUnloadRequest::LoadProgress(deferred_unload) => {
                    loader.avm1_unload_request = if deferred_unload.terminal_progress {
                        Avm1LoaderUnloadRequest::None
                    } else {
                        Avm1LoaderUnloadRequest::CompletedWithoutLoadInit
                    };
                    Some(deferred_unload)
                }
                _ => None,
            }
        };

        if let Some(deferred_unload) = deferred_progress_unload {
            // onLoadComplete has already run. Dispatch unload callbacks now so
            // they run before the loaded movie's first frame. The final unloaded
            // state transition remains deferred until the end of that frame.
            if let Some(clip) = target_clip.as_movie_clip() {
                clip.perform_avm1_unload_movie(
                    uc,
                    deferred_unload.generation,
                    deferred_unload.target,
                    deferred_unload.resolver_base_clip,
                    true,
                );
            }
        }

        Ok(())
    }

    /// Report a movie loader error to script code.
    ///
    /// This is an associated function because we cannot borrow both the update
    /// context and one of it's loaders.
    fn movie_loader_error(
        handle: LoaderHandle,
        uc: &mut UpdateContext<'gc>,
        msg: &str,
        error_code: &'static str,
        status: u16,
        redirected: bool,
        swf_url: String,
    ) -> Result<(), Error> {
        //TODO: Inspect the fetch error.
        //This requires cooperation from the backend to send abstract
        //error types we can actually inspect.
        //This also can get errors from decoding an invalid SWF file,
        //too. We should distinguish those to player code.
        let (clip, vm_data) = match uc.load_manager.get_loader(handle) {
            Some(Self {
                target_clip,
                vm_data,
                ..
            }) => (*target_clip, *vm_data),
            None => return Err(Error::Cancelled),
        };

        // If the SWF can't be loaded, the MovieClip enters the error state
        if let Some(mc) = clip.as_movie_clip() {
            MovieLoader::load_error_swf(mc, uc, swf_url);
        }

        match vm_data {
            MovieLoaderVMData::Avm1 {
                broadcaster,
                base_clip,
            } => {
                if let Some(broadcaster) = broadcaster {
                    let error_message = AvmString::new_ascii_static(uc.gc(), error_code.as_bytes());

                    Avm1::run_stack_frame_for_method(
                        base_clip,
                        broadcaster,
                        istr!(uc, "broadcastMessage"),
                        &[
                            istr!(uc, "onLoadError").into(),
                            clip.object1_or_undef(),
                            error_message.into(),
                            status.into(),
                        ],
                        false,
                        uc,
                    );
                }
            }
            MovieLoaderVMData::Avm2 { loader_info, .. } => {
                let mut activation = Avm2Activation::from_nothing(uc);

                let http_status_evt =
                    Avm2EventObject::http_status_event(&mut activation, status, redirected);

                Avm2::dispatch_event(activation.context, http_status_evt, loader_info.into());

                // FIXME - Match the exact error message and code generated by Flash
                let io_error_evt = Avm2EventObject::io_error_event(&mut activation, msg, 0);

                Avm2::dispatch_event(uc, io_error_evt, loader_info.into());
            }
        }

        let loader = uc.load_manager.get_loader_mut(handle).unwrap();
        loader.loader_status = LoaderStatus::Failed;

        Ok(())
    }

    /// This makes the MovieClip enter the initial loading state in which some
    /// attributes have certain initial loading values to signal that the file is
    /// currently being loaded and neither an error has occurred nor the first frame
    /// has been successfully loaded yet.
    fn load_initial_loading_swf(
        mc: MovieClip<'gc>,
        uc: &mut UpdateContext<'gc>,
        request_url: &str,
        resolved_url: Result<Url, ParseError>,
    ) {
        match resolved_url {
            Err(_) => {
                MovieLoader::load_error_swf(mc, uc, request_url.to_string());
            }
            Ok(url) => {
                // Replacing the movie sets total_frames and frames_loaded correctly.
                // The movie just needs to be the default empty movie with the correct URL.

                let mut initial_loading_movie = SwfMovieData::empty(mc.swf_version(), None);
                initial_loading_movie.set_url(url.to_string());
                let initial_loading_movie = SwfMovie::new(uc.gc(), initial_loading_movie);

                mc.replace_with_movie(uc, Some(initial_loading_movie), true, None);

                if let Some(root) = uc.stage.root_clip()
                    && DisplayObject::ptr_eq(mc.into(), root)
                {
                    // Looks like replacing the root movie also resets its name here.
                    mc.set_default_root_name(uc);
                }
            }
        }
    }

    /// This makes the MovieClip enter the error state in which some attributes have
    /// certain error values to signal that no valid file could be loaded.
    /// An error state movie stub which provides the correct values is created and
    /// loaded.
    ///
    /// This happens if no file could be loaded or if the loaded content is no valid
    /// supported content.
    ///
    /// swf_url is always the final URL obtained after any redirects.
    fn load_error_swf(mc: MovieClip<'gc>, uc: &mut UpdateContext<'gc>, mut swf_url: String) {
        // If a local URL is fetched using the flash plugin, the _url property
        // won't be changed => It keeps being the parent SWF URL.
        if cfg!(target_family = "wasm")
            && let Ok(url) = Url::parse(&swf_url)
            && url.scheme() == "file"
        {
            swf_url = mc.movie().url().to_string();
        };

        let error_movie = SwfMovie::new(uc.gc(), SwfMovieData::error_movie(swf_url));
        // This also sets total_frames correctly
        mc.replace_with_movie(uc, Some(error_movie), true, None);
        mc.set_cur_preload_frame(0);
    }

    /// Event handler morally equivalent to `onLoad` on a movie clip.
    ///
    /// Returns `true` if the loader has completed and should be removed.
    ///
    /// Used to fire listener events on clips and terminate completed loaders.
    fn movie_clip_loaded(
        &mut self,
        queue: &mut ActionQueue<'gc>,
        strings: &StringContext<'gc>,
    ) -> bool {
        match self.loader_status {
            LoaderStatus::Pending => false,
            LoaderStatus::Parsing => false,
            LoaderStatus::Failed => true,
            LoaderStatus::Succeeded => {
                // AVM2 is handled separately
                if !matches!(
                    self.avm1_unload_request,
                    Avm1LoaderUnloadRequest::CompletedWithoutLoadInit
                ) && let MovieLoaderVMData::Avm1 {
                    broadcaster: Some(broadcaster),
                    base_clip,
                } = self.vm_data
                {
                    queue.queue_action(
                        base_clip,
                        ActionType::Method {
                            object: broadcaster,
                            name: istr!(strings, "broadcastMessage"),
                            args: vec![
                                istr!(strings, "onLoadInit").into(),
                                self.target_clip.object1_or_undef(),
                            ],
                        },
                        false,
                    );
                }
                // If the movie was loaded from avm1, clean it up now. If a movie (including an AVM1 movie)
                // was loaded from avm2, clean it up in `run_exit_frame`, after we have a chance to fire
                // the AVM2-side events
                matches!(self.vm_data, MovieLoaderVMData::Avm1 { .. })
            }
        }
    }
}

fn run_file_dialog<D: 'static>(
    uc: &UpdateContext<'_>,
    dialog: OwnedFuture<D, Error>,
    on_result: impl for<'gc> FnOnce(&mut UpdateContext<'gc>, Result<D, Error>) -> Result<(), Error>
    + 'static,
) -> OwnedFuture<(), Error> {
    let player = uc.player_handle();

    Box::pin(async move {
        let dialog_result = dialog.await;

        // Dialog is done, allow opening new dialogs.
        let mut player = player.lock().unwrap();

        player.ui_mut().close_file_dialog();

        player.update(|uc| on_result(uc, dialog_result))
    })
}

fn broadcast_avm1_file_event<'gc>(
    target: Object<'gc>,
    event: AvmString<'gc>,
    activation: &mut Activation<'_, 'gc>,
) -> Result<bool, crate::avm1::Error<'gc>> {
    crate::avm1::globals::object::broadcast_internal(target, &[target.into()], event, activation)
}

/// Display a dialog allowing a user to select a file from an AVM1 scope.
///
/// Returns a future that will be resolved when a file is selected.
pub fn select_file_dialog_avm1<'gc>(
    uc: &UpdateContext<'gc>,
    target_object: Object<'gc>,
    dialog: DialogResultFuture,
) -> OwnedFuture<(), Error> {
    let handle = ObjectHandle::stash(uc, target_object);

    run_file_dialog(uc, dialog, move |uc, dialog_result| {
        let target_object = handle.fetch(uc);

        let NativeObject::FileReference(file_ref) = target_object.native() else {
            panic!("NativeObject must be FileReference")
        };

        let mut activation = Activation::from_stub(uc, ActivationIdentifier::root("[File Dialog]"));

        match dialog_result {
            Ok(FileDialogResult::Selection(selection)) => {
                file_ref.init_from_file_selection(&mut activation, &*selection);
                broadcast_avm1_file_event(target_object, istr!("onSelect"), &mut activation)?;
            }
            Ok(FileDialogResult::Canceled) => {
                broadcast_avm1_file_event(target_object, istr!("onCancel"), &mut activation)?;
            }
            Err(err) => {
                tracing::warn!("Error on file dialog: {:?}", err);
            }
        }

        Ok(())
    })
}

/// Display a multi-file selection dialog from an AVM1 scope (`FileReferenceList.browse`).
///
/// Returns a future that will be resolved when files are selected or the dialog is canceled.
pub fn select_multi_file_dialog_avm1<'gc>(
    uc: &UpdateContext<'gc>,
    target_object: Object<'gc>,
    dialog: MultiDialogResultFuture,
) -> OwnedFuture<(), Error> {
    let handle = ObjectHandle::stash(uc, target_object);

    run_file_dialog(uc, dialog, move |uc, dialog_result| {
        let target_object = handle.fetch(uc);

        let mut activation = Activation::from_stub(uc, ActivationIdentifier::root("[File Dialog]"));

        match dialog_result {
            Ok(MultiFileDialogResult::Selection(selections)) => {
                let file_list = crate::avm1::globals::file_reference_list::build_file_list(
                    &mut activation,
                    &selections,
                );
                target_object.define_value(
                    activation.gc(),
                    istr!("fileList"),
                    file_list.into(),
                    Attribute::DONT_ENUM | Attribute::DONT_DELETE | Attribute::READ_ONLY,
                );

                broadcast_avm1_file_event(target_object, istr!("onSelect"), &mut activation)?;
            }
            Ok(MultiFileDialogResult::Canceled) => {
                broadcast_avm1_file_event(target_object, istr!("onCancel"), &mut activation)?;
            }
            Err(err) => {
                tracing::warn!("Error on file dialog: {:?}", err);
            }
        }

        Ok(())
    })
}

/// Display a dialog allowing a user to select a file from an AVM2 scope.
///
/// Returns a future that will be resolved when a file is selected.
pub fn select_file_dialog_avm2<'gc>(
    uc: &UpdateContext<'gc>,
    target_object: FileReferenceObject<'gc>,
    dialog: DialogResultFuture,
) -> OwnedFuture<(), Error> {
    let handle = FileReferenceObjectHandle::stash(uc, target_object);

    run_file_dialog(uc, dialog, move |uc, dialog_result| {
        let target_object = handle.fetch(uc);

        match dialog_result {
            Ok(FileDialogResult::Selection(selection)) => {
                target_object.init_from_file_selection(selection);

                let select_event = Avm2EventObject::bare_default_event(uc, "select");
                Avm2::dispatch_event(uc, select_event, target_object.into());
            }
            Ok(FileDialogResult::Canceled) => {
                let cancel_event = Avm2EventObject::bare_default_event(uc, "cancel");
                Avm2::dispatch_event(uc, cancel_event, target_object.into());
            }
            Err(err) => {
                tracing::warn!("Error on file dialog: {:?}", err);
            }
        }

        Ok(())
    })
}

/// Display a dialog allowing a user to save a file to disk from an AVM2 scope.
pub fn save_file_dialog<'gc>(
    uc: &UpdateContext<'gc>,
    target_object: FileReferenceObject<'gc>,
    dialog: DialogResultFuture,
    data: Vec<u8>,
) -> OwnedFuture<(), Error> {
    let handle = FileReferenceObjectHandle::stash(uc, target_object);

    run_file_dialog(uc, dialog, move |uc, dialog_result| {
        let target_object = handle.fetch(uc);

        match dialog_result {
            Ok(FileDialogResult::Selection(mut selection)) => {
                selection.write_and_refresh(&data);
                target_object.init_from_file_selection(selection);

                let mut activation = Avm2Activation::from_nothing(uc);

                let select_event =
                    Avm2EventObject::bare_default_event(activation.context, "select");
                Avm2::dispatch_event(activation.context, select_event, target_object.into());

                let open_event = Avm2EventObject::bare_default_event(activation.context, "open");
                Avm2::dispatch_event(activation.context, open_event, target_object.into());

                let progress_evt = Avm2EventObject::progress_event(
                    &mut activation,
                    "progress",
                    data.len(),
                    data.len(),
                );
                Avm2::dispatch_event(activation.context, progress_evt, target_object.into());

                let complete_event =
                    Avm2EventObject::bare_default_event(activation.context, "complete");
                Avm2::dispatch_event(activation.context, complete_event, target_object.into());
            }
            Ok(FileDialogResult::Canceled) => {
                let cancel_event = Avm2EventObject::bare_default_event(uc, "cancel");
                Avm2::dispatch_event(uc, cancel_event, target_object.into());
            }
            Err(err) => {
                tracing::warn!("Save dialog had an error {:?}", err);
            }
        }

        Ok(())
    })
}

/// Display a dialog allowing a user to download a file.
///
/// Fetches the data from `url`, saves the data to the selected destination and processes callbacks
/// by calling methods on the provided AVM1 `FileReference` object.
///
/// Returns a future that will be resolved when a file is selected and the download has completed.
pub fn download_file_dialog<'gc>(
    uc: &UpdateContext<'gc>,
    target_object: Object<'gc>,
    dialog: DialogResultFuture,
    url: String,
) -> OwnedFuture<(), Error> {
    let player = uc.player_handle();
    let target_object = ObjectHandle::stash(uc, target_object);

    Box::pin(async move {
        let dialog_result = dialog.await;

        // Dialog is done, allow opening new dialogs
        player.lock().unwrap().ui_mut().close_file_dialog();

        // onSelect and onCancel are called as soon as the dialog is closed,
        // before the download starts.
        let post_data =
            with_file_reference(&player, &target_object, |activation, object, file_ref| {
                match &dialog_result {
                    Ok(FileDialogResult::Selection(selection)) => {
                        file_ref.init_from_file_selection(activation, selection.as_ref());
                        broadcast_avm1_file_event(object, istr!("onSelect"), activation)?;
                    }
                    Ok(FileDialogResult::Canceled) => {
                        broadcast_avm1_file_event(object, istr!("onCancel"), activation)?;
                    }
                    Err(err) => tracing::warn!("Download dialog had an error {:?}", err),
                }

                Ok(file_ref.post_data().map(|post_data| post_data.to_string()))
            })?;

        let Ok(FileDialogResult::Selection(mut selection)) = dialog_result else {
            return Ok(());
        };

        // Like Flash Player, send `postData` as the body of a POST request.
        let request = match post_data {
            Some(post_data) => Request::post(
                url.clone(),
                Some((
                    // TODO: Find out whether Flash Player on Windows encodes postData
                    // with the system codepage when System.useCodepage is set.
                    post_data.into_bytes(),
                    "application/x-www-form-urlencoded".to_string(),
                )),
            ),
            None => Request::get(url.clone()),
        };

        // Doing this in two steps to prevent holding the player lock during fetch
        let future = player.lock().unwrap().fetch(request, FetchReason::Other);
        let mut response = match future.await {
            Ok(response) => response,
            Err(response) => {
                return with_file_reference(&player, &target_object, |activation, object, _| {
                    report_download_error(activation, object, &url, response.error)
                });
            }
        };

        let total_bytes = response.expected_length().ok().flatten();
        with_file_reference(&player, &target_object, |activation, object, _| {
            broadcast_avm1_file_event(object, istr!("onOpen"), activation)?;

            Ok(())
        })?;

        // Like Flash Player, report the progress for every chunk of the
        // response as it arrives.
        let mut body = Vec::new();
        loop {
            let chunk = match response.next_chunk().await {
                Ok(chunk) => chunk,
                // Like Flash Player, treat a response that breaks off before
                // any data like an empty one.
                Err(err) if body.is_empty() => {
                    tracing::warn!("Download of {url} failed: {err:?}");
                    break;
                }
                // Like Flash Player, complete the download with what arrived
                // before the response broke off.
                Err(err) => {
                    tracing::warn!("Download of {url} broke off: {err:?}");

                    None
                }
            };

            match chunk {
                Some(chunk) if chunk.is_empty() => {}
                Some(chunk) => {
                    body.extend_from_slice(&chunk);
                    let loaded = body.len() as u64;
                    // Flash Player reports an unknown length as -1.
                    let total = total_bytes.map_or(-1.0, |total| total as f64);

                    with_file_reference(&player, &target_object, |activation, object, _| {
                        let args = [object.into(), Value::from_u64_lossy(loaded), total.into()];
                        broadcast_internal(object, &args, istr!("onProgress"), activation)?;

                        Ok(())
                    })?;
                }
                // Flash Player treats an empty response as an error.
                None if body.is_empty() => {
                    tracing::warn!("Download of {url} returned no data");
                    break;
                }
                None => {
                    // onComplete expects to receive the current state of the
                    // file, so write it before invoking the callback.
                    selection.write_and_refresh(&body);

                    return with_file_reference(
                        &player,
                        &target_object,
                        |activation, object, file_ref| {
                            file_ref.init_from_file_selection(activation, selection.as_ref());
                            broadcast_avm1_file_event(object, istr!("onComplete"), activation)?;

                            Ok(())
                        },
                    );
                }
            }
        }

        with_file_reference(&player, &target_object, |activation, object, _| {
            broadcast_avm1_file_event(object, istr!("onIOError"), activation)?;

            Ok(())
        })
    })
}

/// Runs `f` with the AVM1 `FileReference` object `target` of a file
/// operation, in a new update of the player.
fn with_file_reference<R>(
    player: &Mutex<Player>,
    target: &ObjectHandle,
    f: impl for<'gc> FnOnce(
        &mut Activation<'_, 'gc>,
        Object<'gc>,
        Avm1FileReferenceObject<'gc>,
    ) -> Result<R, Error>,
) -> Result<R, Error> {
    player.lock().unwrap().update(|uc| {
        let object = target.fetch(uc);
        let NativeObject::FileReference(file_ref) = object.native() else {
            panic!("NativeObject must be FileReference");
        };

        let mut activation = Activation::from_stub(uc, ActivationIdentifier::root("[File Dialog]"));

        f(&mut activation, object, file_ref)
    })
}

/// Escapes a field or file name for a `multipart/form-data` header, like
/// Flash Player and browsers do.
fn escape_form_data_name(name: &str) -> String {
    name.replace('"', "%22")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Calls the listeners of an AVM1 `FileReference` for a download that failed,
/// either without a response or with an HTTP error status.
fn report_download_error<'gc>(
    activation: &mut Activation<'_, 'gc>,
    target_object: Object<'gc>,
    url: &str,
    error: Error,
) -> Result<(), Error> {
    match error {
        Error::InvalidDomain(_) => {
            activation
                .context
                .avm_trace(&format!("Error opening URL '{url}'"));

            broadcast_internal(
                target_object,
                &[target_object.into()],
                istr!("onIOError"),
                activation,
            )?;
        }
        Error::HttpNotOk(_, _, _, body_len) => {
            // If the error happens before the connection is
            // established, then don't invoke onOpen
            broadcast_internal(
                target_object,
                &[target_object.into()],
                istr!("onOpen"),
                activation,
            )?;

            activation
                .context
                .avm_trace(&format!("Error opening URL '{url}'"));

            broadcast_internal(
                target_object,
                &[target_object.into()],
                istr!("onIOError"),
                activation,
            )?;

            // Flash still executes the onProgress callback, even after an error
            // However it should only be called if the error occurred after the connection was established
            broadcast_internal(
                target_object,
                &[
                    target_object.into(),
                    Value::from_u64_lossy(body_len),
                    Value::from_u64_lossy(body_len),
                ],
                istr!("onProgress"),
                activation,
            )?;
        }
        Error::FetchError(_) => {
            // If the error happens before the connection is
            // established, then don't invoke onOpen
            broadcast_internal(
                target_object,
                &[target_object.into()],
                istr!("onOpen"),
                activation,
            )?;

            activation
                .context
                .avm_trace(&format!("Error opening URL '{url}'"));

            broadcast_internal(
                target_object,
                &[target_object.into()],
                istr!("onIOError"),
                activation,
            )?;
        }
        _ => {
            tracing::warn!("Unhandled non-fetch error on download: {:?}", error);
        }
    }

    Ok(())
}

/// Uploads the given `data` to the provided `url`.
/// `file_name` is sent along with the data, as part of the multipart/form-data body,
/// in the field named `field_name`. `post_data` is a URL-encoded variable string whose
/// variables are sent as additional form fields.
///
/// `target_object` is the AVM1 `FileReference` object which initialized the upload.
///
/// Returns a future that will be resolved when the file upload has completed.
pub fn upload_file<'gc>(
    uc: &UpdateContext<'gc>,
    target_object: Object<'gc>,
    url: String,
    data: Vec<u8>,
    file_name: String,
    field_name: String,
    post_data: Option<String>,
) -> OwnedFuture<(), Error> {
    let player = uc.player_handle();
    let target_object = ObjectHandle::stash(uc, target_object);

    Box::pin(async move {
        let total_size_bytes = data.len();

        // Lowercase: the web backend sends the MIME type through `Blob.type`,
        // which is ASCII-lowercased by the browser.
        const BOUNDARY: &str = "----------ruffleformboundaryei4ch2ei4gl6";
        let boundary_bytes = BOUNDARY.as_bytes();

        let mut out_data = Vec::new();
        let mut contains_boundary = false;

        let mut add_field = |name: &str, filename: Option<&str>, value: &[u8]| {
            let name = escape_form_data_name(name);
            let filename = filename.map(escape_form_data_name);

            contains_boundary |= [
                name.as_bytes(),
                filename.as_deref().unwrap_or_default().as_bytes(),
                value,
            ]
            .into_iter()
            .any(|part| memmem::find(part, boundary_bytes).is_some());

            let start: &[&[u8]] = &[
                b"--",
                boundary_bytes,
                b"\r\nContent-Disposition: form-data; name=\"",
                name.as_bytes(),
                b"\"",
            ];

            let file: &[&[u8]] = match &filename {
                Some(filename) => &[
                    b"; filename=\"",
                    filename.as_bytes(),
                    b"\"\r\nContent-Type: application/octet-stream",
                ],
                None => &[],
            };

            let end: &[&[u8]] = &[b"\r\n\r\n", value, b"\r\n"];

            out_data.extend([start, file, end].into_iter().flatten().copied().flatten());
        };

        add_field("Filename", None, file_name.as_bytes());

        if let Some(post_data) = &post_data {
            for (key, value) in form_urlencoded::parse(post_data.as_bytes()) {
                add_field(&key, None, value.as_bytes());
            }
        }

        add_field(&field_name, Some(&file_name), &data);
        add_field("Upload", None, b"Submit Query");
        let closing: [&[u8]; 3] = [b"--", boundary_bytes, b"--\r\n"];
        out_data.extend(closing.into_iter().flatten());

        if contains_boundary {
            tracing::error!("File upload data contains boundary separator, request cannot be sent");

            return Err(Error::Cancelled);
        }

        let req = Request::post(
            url,
            Some((
                out_data,
                format!("multipart/form-data; boundary={BOUNDARY}"),
            )),
        );
        // Doing this in two steps to prevent holding the player lock during fetch
        let future = player.lock().unwrap().fetch(req, FetchReason::Other);
        let result = wait_for_full_response(future).await;

        // Fire the load handler.
        player.lock().unwrap().update(|uc| -> Result<(), Error> {
            let target_object = target_object.fetch(uc);

            let mut activation =
                Activation::from_stub(uc, ActivationIdentifier::root("[File Dialog]"));

            use crate::avm1::globals::object::broadcast_internal;
            broadcast_internal(
                target_object,
                &[target_object.into()],
                istr!("onOpen"),
                &mut activation,
            )?;

            match result {
                Ok((body, _, _, _)) => {
                    broadcast_internal(
                        target_object,
                        &[
                            target_object.into(),
                            Value::from_usize_lossy(total_size_bytes),
                            Value::from_usize_lossy(total_size_bytes),
                        ],
                        istr!("onProgress"),
                        &mut activation,
                    )?;

                    broadcast_internal(
                        target_object,
                        &[target_object.into()],
                        istr!("onComplete"),
                        &mut activation,
                    )?;

                    if !body.is_empty() {
                        let data = AvmString::new_utf8_bytes(activation.gc(), &body);

                        broadcast_internal(
                            target_object,
                            &[target_object.into(), data.into()],
                            istr!("onUploadCompleteData"),
                            &mut activation,
                        )?;
                    }
                }
                Err(err) => {
                    // If the error was due to the domain not existing, then this should call
                    // onIoError only
                    // If the error was instead due to the server returning a non successful response code,
                    // this should call onProgress with the size of the error response body,
                    // then should call onHTTPError

                    match err.error {
                        Error::InvalidDomain(_) => {
                            broadcast_internal(
                                target_object,
                                &[target_object.into()],
                                istr!("onIOError"),
                                &mut activation,
                            )?;
                        }
                        Error::HttpNotOk(_, status, _, _) => {
                            broadcast_internal(
                                target_object,
                                &[
                                    target_object.into(),
                                    Value::from_usize_lossy(total_size_bytes),
                                    Value::from_usize_lossy(total_size_bytes),
                                ],
                                istr!("onProgress"),
                                &mut activation,
                            )?;

                            broadcast_internal(
                                target_object,
                                &[target_object.into(), status.into()],
                                istr!("onHTTPError"),
                                &mut activation,
                            )?;
                        }
                        Error::FetchError(msg) => {
                            tracing::warn!("Unhandled fetch error: {:?}", msg);
                            // For now we will just handle this like a dns error
                            broadcast_internal(
                                target_object,
                                &[target_object.into()],
                                istr!("onIOError"),
                                &mut activation,
                            )?;
                        }
                        _ => {
                            // We got something other than a FetchError from calling fetch, this should be unlikely
                            tracing::warn!("Unhandled non-fetch error on upload: {:?}", err.error);
                        }
                    }
                }
            }

            Ok(())
        })
    })
}
