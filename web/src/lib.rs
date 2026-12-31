#![deny(clippy::unwrap_used)]

//! Ruffle web frontend.
mod audio;
mod builder;
mod external_interface;
mod input;
mod log_adapter;
mod navigator;
mod storage;
mod ui;
mod zip;

use crate::builder::RuffleInstanceBuilder;
use external_interface::{external_to_js_value, js_to_external_value};
use input::{web_input_to_ruffle_key_descriptor, web_to_ruffle_text_control};
use js_sys::{Error as JsError, Uint8Array};
use ruffle_core::context::UpdateContext;
use ruffle_core::context_menu::ContextMenuCallback;
use ruffle_core::events::{GamepadButton, MouseButton, MouseWheelDelta, TextControlCode};
use ruffle_core::tag_utils::SwfMovieData;
use ruffle_core::{FloatDuration, Player, PlayerEvent, StaticCallstack, ViewportDimensions};
use ruffle_web_common::JsResult;
use serde::Serialize;
use slotmap::{SlotMap, new_key_type};
use std::any::Any;
use std::collections::HashSet;
use std::rc::Rc;
use std::str::FromStr;
use std::sync::Once;
use std::sync::{Arc, Mutex};
use std::{
    cell::{Cell, RefCell},
    error::Error,
    num::NonZeroI32,
};
use tracing_subscriber::layer::{Layered, SubscriberExt};
use tracing_subscriber::registry::Registry;
use tracing_wasm::{WASMLayer, WASMLayerConfigBuilder};
use ui::WebUiBackend;
use url::Url;
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::prelude::*;
use web_sys::{
    AddEventListenerOptions, ClipboardEvent, Element, ErrorEvent, Event, EventTarget, FocusEvent,
    Gamepad as WebGamepad, GamepadButton as WebGamepadButton, HtmlCanvasElement, HtmlElement,
    KeyboardEvent, Node, PageTransitionEvent, PointerEvent, ShadowRoot, WebGlContextEvent,
    WheelEvent, Window,
};

static RUFFLE_GLOBAL_PANIC: Once = Once::new();

new_key_type! {
    /// An opaque handle to a `RuffleInstance` inside the pool.
    ///
    /// This type is exported to JS, and is used to interact with the library.
    #[wasm_bindgen]
    pub struct RuffleHandle;
}

thread_local! {
    /// We store the actual instances of the ruffle core in a static pool.
    /// This gives us a clear boundary between the JS side and Rust side, avoiding
    /// issues with lifetimes and type parameters (which cannot be exported with wasm-bindgen).
    static INSTANCES: RefCell<SlotMap<RuffleHandle, RefCell<RuffleInstance>>> = RefCell::new(SlotMap::with_key());

    static CURRENT_CONTEXT: RefCell<Option<*mut UpdateContext<'static>>> = const { RefCell::new(None) };
}

type AnimationHandler = Closure<dyn FnMut(f64)>;

struct JsCallback<E> {
    target: EventTarget,
    name: &'static str,
    is_capture: bool,
    closure: Closure<dyn FnMut(E)>,
}

impl<E: FromWasmAbi + 'static> JsCallback<E> {
    pub fn register<T: AsRef<EventTarget>, C: FnMut(E) + 'static>(
        target: &T,
        name: &'static str,
        is_capture: bool,
        closure: C,
    ) -> Self {
        let target = target.as_ref();
        let closure = Closure::new(closure);

        let options = AddEventListenerOptions::new();
        options.set_passive(false);
        options.set_capture(is_capture);
        target
            .add_event_listener_with_callback_and_add_event_listener_options(
                name,
                closure.as_ref().unchecked_ref(),
                &options,
            )
            .warn_on_error();

        Self {
            target: target.clone(),
            name,
            is_capture,
            closure,
        }
    }
}

impl<E> Drop for JsCallback<E> {
    fn drop(&mut self) {
        self.target
            .remove_event_listener_with_callback_and_bool(
                self.name,
                self.closure.as_ref().unchecked_ref(),
                self.is_capture,
            )
            .warn_on_error()
    }
}

struct RuffleInstance {
    core: Arc<Mutex<Player>>,
    callstack: Option<StaticCallstack>,
    js_player: JavascriptPlayer,
    canvas: HtmlCanvasElement,
    canvas_width: i32,
    canvas_height: i32,
    device_pixel_ratio: f64,
    window: Window,
    timestamp: Option<f64>,
    animation_handler: Option<AnimationHandler>, // requestAnimationFrame callback
    animation_handler_id: Option<NonZeroI32>,    // requestAnimationFrame id
    background_tick_mode: bool,
    mouse_move_callback: Option<JsCallback<PointerEvent>>,
    mouse_enter_callback: Option<JsCallback<PointerEvent>>,
    mouse_leave_callback: Option<JsCallback<PointerEvent>>,
    mouse_down_callback: Option<JsCallback<PointerEvent>>,
    mouse_up_callback: Option<JsCallback<PointerEvent>>,
    mouse_wheel_callback: Option<JsCallback<WheelEvent>>,
    key_down_callback: Option<JsCallback<Event>>,
    key_up_callback: Option<JsCallback<Event>>,
    paste_callback: Option<JsCallback<ClipboardEvent>>,
    pageshow_callback: Option<JsCallback<PageTransitionEvent>>,
    pagehide_callback: Option<JsCallback<PageTransitionEvent>>,
    focusin_callback: Option<JsCallback<FocusEvent>>,
    focusout_callback: Option<JsCallback<FocusEvent>>,
    player_focusout_callback: Option<JsCallback<FocusEvent>>,
    pointer_up_callback: Option<JsCallback<PointerEvent>>,
    pointer_cancel_callback: Option<JsCallback<PointerEvent>>,
    window_blur_callback: Option<JsCallback<Event>>,
    focus_on_press_callback: Option<JsCallback<PointerEvent>>,
    webglcontextlost_callback: Option<JsCallback<WebGlContextEvent>>,
    has_focus: bool,
    /// Physical keys whose keydown events were forwarded to the core and await keyup.
    forwarded_keys_down: Rc<RefCell<HashSet<(String, u32)>>>,
    trace_observer: Rc<RefCell<JsValue>>,
    log_subscriber: Arc<Layered<WASMLayer, Registry>>,
    pressed_buttons: Vec<GamepadButton>,
}

#[wasm_bindgen(raw_module = "./internal/player/inner.js")]
unsafe extern "C" {
    #[derive(Clone)]
    pub type JavascriptPlayer;

    #[wasm_bindgen(method, js_name = "onCallbackAvailable")]
    fn on_callback_available(this: &JavascriptPlayer, name: &str);

    #[wasm_bindgen(method, js_name = "getObjectId")]
    fn get_object_id(this: &JavascriptPlayer) -> Option<String>;

    #[wasm_bindgen(method, catch, js_name = "callFSCommand")]
    fn call_fs_command(this: &JavascriptPlayer, command: &str, args: &str)
    -> Result<bool, JsValue>;

    #[wasm_bindgen(method)]
    fn panic(this: &JavascriptPlayer, error: &JsError);

    #[wasm_bindgen(method, js_name = "displayRootMovieDownloadFailedMessage")]
    fn display_root_movie_download_failed_message(
        this: &JavascriptPlayer,
        invalid_swf: bool,
        fetch_error: String,
    );

    #[wasm_bindgen(method, js_name = "displayRestoredFromBfcacheMessage")]
    fn display_restored_from_bfcache_message(this: &JavascriptPlayer);

    #[wasm_bindgen(method, js_name = "displayMessage")]
    fn display_message(this: &JavascriptPlayer, message: &str);

    #[wasm_bindgen(method, getter, js_name = "isFullscreen")]
    fn is_fullscreen(this: &JavascriptPlayer) -> bool;

    #[wasm_bindgen(catch, method, js_name = "setFullscreen")]
    fn set_fullscreen(this: &JavascriptPlayer, is_full: bool) -> Result<(), JsValue>;

    #[wasm_bindgen(method, js_name = "setMetadata")]
    fn set_metadata(this: &JavascriptPlayer, metadata: JsValue);

    #[wasm_bindgen(method, js_name = "openVirtualKeyboard")]
    fn open_virtual_keyboard(this: &JavascriptPlayer);

    #[wasm_bindgen(method, js_name = "closeVirtualKeyboard")]
    fn close_virtual_keyboard(this: &JavascriptPlayer);

    #[wasm_bindgen(method, js_name = "isVirtualKeyboardFocused")]
    fn is_virtual_keyboard_focused(this: &JavascriptPlayer) -> bool;

    #[wasm_bindgen(method, js_name = "isMovieFocused")]
    fn is_movie_focused(this: &JavascriptPlayer) -> bool;

    #[wasm_bindgen(method, js_name = "hasVisibleOverlayButton")]
    fn has_visible_overlay_button(this: &JavascriptPlayer) -> bool;

    #[wasm_bindgen(method, js_name = "isPlayerFocused")]
    fn is_player_focused(this: &JavascriptPlayer) -> bool;

    #[wasm_bindgen(method, js_name = "isFirstTabStopInPlayerShadowRoot")]
    fn is_first_tab_stop_in_player_shadow_root(this: &JavascriptPlayer) -> bool;

    #[wasm_bindgen(method, js_name = "isTabExitPrepared")]
    fn is_tab_exit_prepared(this: &JavascriptPlayer) -> bool;

    #[wasm_bindgen(method, js_name = "isPlayerPointerDown")]
    fn is_player_pointer_down(this: &JavascriptPlayer) -> bool;

    #[wasm_bindgen(method, js_name = "prepareForTabExit")]
    fn prepare_for_tab_exit(this: &JavascriptPlayer);

    #[wasm_bindgen(method, js_name = "finishTabExit")]
    fn finish_tab_exit(this: &JavascriptPlayer, event: &KeyboardEvent);

    #[wasm_bindgen(method, js_name = "displayUnsupportedVideo")]
    fn display_unsupported_video(this: &JavascriptPlayer, url: &str);

    #[wasm_bindgen(method, js_name = "displayClipboardModal")]
    fn display_clipboard_modal(this: &JavascriptPlayer, access_denied: bool);

    #[wasm_bindgen(method, js_name = "suppressContextMenu")]
    fn suppress_context_menu(this: &JavascriptPlayer);

    #[wasm_bindgen(method, js_name = "reloadWithCanvasRenderer")]
    fn reload_with_canvas_renderer(this: &JavascriptPlayer);
}

#[derive(Debug, Clone)]
pub struct SocketProxy {
    host: String,
    port: u16,

    proxy_url: String,
}

/// Metadata about the playing SWF file to be passed back to JavaScript.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MovieMetadata {
    width: f64,
    height: f64,
    frame_rate: f32,
    num_frames: u16,
    swf_version: u8,
    background_color: Option<String>,
    is_action_script_3: bool,
    #[serde(rename = "uncompressedLength")]
    uncompressed_len: i32,
}

#[derive(Debug, Clone, Copy)]
pub enum ScrollingBehavior {
    Always,
    Never,
    Smart,
}

#[derive(Debug, Clone, Copy)]
pub enum DeviceFontRenderer {
    Embedded,
    Canvas,
}

#[wasm_bindgen]
impl RuffleHandle {
    /// Stream an arbitrary movie file from (presumably) the Internet.
    ///
    /// This method should only be called once per player.
    ///
    /// `parameters` are *extra* parameters to set on the LoaderInfo -
    /// parameters from `movie_url` query parameters will be automatically added.
    pub fn stream_from(&self, movie_url: String, parameters: JsValue) -> Result<(), JsValue> {
        let _ = self.with_core_mut(|core| {
            let parameters_to_load = parse_movie_parameters(&parameters);

            let ruffle = *self;
            let on_metadata = move |swf_header: &ruffle_core::swf::HeaderExt| {
                ruffle.on_metadata(swf_header);
            };

            core.fetch_root_movie(movie_url, parameters_to_load, Box::new(on_metadata));
        });
        Ok(())
    }

    /// Play an arbitrary movie on this instance.
    ///
    /// This method should only be called once per player.
    pub fn load_data(
        &self,
        swf_data: Uint8Array,
        parameters: JsValue,
        swf_name: String,
    ) -> Result<(), JsValue> {
        let window = web_sys::window().ok_or("Expected window")?;
        let mut url = Url::from_str(&window.location().href()?)
            .map_err(|e| format!("Error creating url: {e}"))?;
        url.set_query(None);
        url.set_fragment(None);
        if let Ok(mut segments) = url.path_segments_mut() {
            segments.pop();
            segments.push(&swf_name);
        }

        let mut movie = SwfMovieData::from_data(&swf_data.to_vec(), url.to_string(), None, None)
            .map_err(|e| {
                let _ = self.with_core_mut(|core| {
                    core.ui_mut()
                        .display_root_movie_download_failed_message(true, e.to_string());
                });
                format!("Error loading movie: {e}")
            })?;
        movie.append_parameters(parse_movie_parameters(&parameters));

        self.on_metadata(movie.header());

        let _ = self.with_core_mut(move |core| {
            core.update(|uc| {
                uc.set_root_movie(movie);
            });
        });

        Ok(())
    }

    pub fn play(&self) {
        let _ = self.with_core_mut(|core| {
            core.set_is_playing(true);
        });
    }

    pub fn pause(&self) {
        let _ = self.with_core_mut(|core| {
            core.set_is_playing(false);
        });
    }

    pub fn is_playing(&self) -> bool {
        self.with_core(|core| core.is_playing()).unwrap_or_default()
    }

    /// Switches to background tick mode, pausing the normal animation loop.
    /// Use `tick_for_background` to advance the player while the tab is hidden.
    pub fn enable_background_tick_mode(&self) {
        let _ = self.with_instance_mut(|instance| {
            if let Some(id) = instance.animation_handler_id.take() {
                let _ = instance.window.cancel_animation_frame(id.into());
            }
            instance.background_tick_mode = true;
        });
    }

    /// Leaves background tick mode and reschedules the normal animation loop.
    /// Does not tick the core itself.
    pub fn restart_animation_loop(&self) {
        let _ = self.with_instance_mut(|instance| {
            instance.background_tick_mode = false;
            if let Some(handler) = &instance.animation_handler {
                let id = instance
                    .window
                    .request_animation_frame(handler.as_ref().unchecked_ref())
                    .unwrap_or_default();
                instance.animation_handler_id = NonZeroI32::new(id);
            }
        });
    }

    /// Ticks the game core once. Intended to be called from a Web Worker loop
    /// after calling `enable_background_tick_mode`.
    pub fn tick_for_background(&self, timestamp: f64) {
        self.tick(timestamp);
    }

    pub fn has_focus(&self) -> bool {
        self.with_instance(|instance| instance.has_focus)
            .unwrap_or_default()
    }

    pub fn volume(&self) -> f32 {
        self.with_core(|core| core.volume()).unwrap_or_default()
    }

    pub fn set_volume(&self, value: f32) {
        let _ = self.with_core_mut(|core| core.set_volume(value));
    }

    pub fn renderer_debug_info(&self) -> JsValue {
        self.with_core(|core| JsValue::from_str(&core.renderer().debug_info()))
            .unwrap_or(JsValue::NULL)
    }

    pub fn renderer_name(&self) -> JsValue {
        self.with_core(|core| JsValue::from_str(core.renderer().name()))
            .unwrap_or(JsValue::NULL)
    }

    // after the context menu is closed, remember to call `clear_custom_menu_items`!
    pub fn prepare_context_menu(&self) -> JsValue {
        self.with_core_mut(|core| {
            let info = core.prepare_context_menu();
            serde_wasm_bindgen::to_value(&info).unwrap_or(JsValue::UNDEFINED)
        })
        .unwrap_or(JsValue::UNDEFINED)
    }

    pub async fn run_context_menu_callback(&self, index: usize) {
        let is_paste = self
            .with_core_mut(|core| {
                let is_paste = core.mutate_with_update_context(|context| {
                    matches!(
                        context
                            .current_context_menu
                            .as_ref()
                            .map(|menu| menu.callback(index)),
                        Some(ContextMenuCallback::TextControl {
                            code: TextControlCode::Paste,
                            ..
                        })
                    )
                });
                if !is_paste {
                    core.run_context_menu_callback(index)
                }
                is_paste
            })
            .unwrap_or_default();

        // When the user selects paste, we need to use the Clipboard API which
        // requests the clipboard asynchronously, so that the browser can ask for permission.
        if is_paste {
            self.run_context_menu_callback_paste(index).await;
        }
    }

    async fn run_context_menu_callback_paste(&self, index: usize) {
        let window = web_sys::window().expect("Missing window");
        let navigator = window.navigator();
        // The Clipboard API is unavailable on e.g. non-secure pages.
        if !JsValue::from_str("clipboard").js_in(&navigator) {
            tracing::warn!("Clipboard unsupported");
            let _ = self.with_instance(|inst| inst.js_player.display_clipboard_modal(false));
            return;
        }
        let clipboard = window.navigator().clipboard();

        let promise = clipboard.read_text();
        tracing::debug!("Requested text from clipboard");
        let clipboard = wasm_bindgen_futures::JsFuture::from(promise)
            .await
            .ok()
            .and_then(|value| value.as_string());
        let Some(clipboard) = clipboard else {
            tracing::warn!("Clipboard permission denied");
            let _ = self.with_instance(|inst| inst.js_player.display_clipboard_modal(true));
            return;
        };

        if !clipboard.is_empty() {
            let _ = self.with_core_mut(|core| {
                core.mutate_with_update_context(|context| {
                    <dyn Any>::downcast_mut::<WebUiBackend>(context.ui)
                        .expect("Web UI backend")
                        .set_clipboard_content_buffer(clipboard);
                });
                core.run_context_menu_callback(index);
            });
        } else {
            tracing::info!("Clipboard was empty");
        }
    }

    pub fn set_fullscreen(&self, is_fullscreen: bool) {
        let _ = self.with_core_mut(|core| core.set_fullscreen(is_fullscreen));
    }

    pub fn clear_custom_menu_items(&self) {
        let _ = self.with_core_mut(Player::clear_custom_menu_items);
    }

    pub fn destroy(&self) {
        // Remove instance from the active list.
        let _ = self.remove_instance();
        // Instance is dropped at this point.
    }

    pub fn call_exposed_callback(
        &self,
        name: &str,
        #[expect(clippy::boxed_local)] // for js_bind
        args: Box<[JsValue]>,
    ) -> JsValue {
        let args = args.iter().map(js_to_external_value);

        // Re-entrant callbacks need to return through the hole that was punched through for them
        // We record the context of external functions, and then if we get an internal callback
        // during the same call we'll reuse that.
        // This is unsafe by nature. I don't know any safe way to do this.
        if let Some(context) = CURRENT_CONTEXT.with(|v| *v.borrow()) {
            unsafe {
                if let Some(callback) = (*context).external_interface.get_callback(name) {
                    return external_to_js_value(callback.call(&mut *context, name, args));
                }
            }
        }

        self.with_core_mut(|core| external_to_js_value(core.call_internal_interface(name, args)))
            .unwrap_or(JsValue::UNDEFINED)
    }

    pub fn set_trace_observer(&self, observer: JsValue) {
        let _ = self.with_instance(|instance| {
            *instance.trace_observer.borrow_mut() = observer;
        });
    }

    /// Returns the web AudioContext used by this player.
    /// Returns `None` if the audio backend does not use Web Audio.
    pub fn audio_context(&self) -> Option<web_sys::AudioContext> {
        self.with_core_mut(|core| {
            <dyn Any>::downcast_ref::<audio::WebAudioBackend>(core.audio())
                .map(|audio| audio.audio_context().clone())
        })
        .unwrap_or_default()
    }

    /// Returns whether the `simd128` target feature was enabled at build time.
    /// This is intended to discriminate between the two WebAssembly module
    /// versions, one of which uses WebAssembly extensions, and the other one
    /// being "vanilla". `simd128` is used as proxy for most extensions, since
    /// no other WebAssembly target feature is exposed to `cfg!`.
    pub fn is_wasm_simd_used() -> bool {
        cfg!(target_feature = "simd128")
    }
}

impl RuffleHandle {
    async fn new_internal(
        parent: HtmlElement,
        js_player: JavascriptPlayer,
        config: RuffleInstanceBuilder,
    ) -> Result<Self, Box<dyn Error>> {
        let log_subscriber = config.create_log_subscriber();
        let _subscriber = tracing::subscriber::set_default(log_subscriber.clone());
        let window = web_sys::window().ok_or("Expected window")?;

        let player = config
            .create_player(js_player.clone(), log_subscriber.clone())
            .await?;

        player
            .core
            .lock()
            .expect("Ruffle player mutex is not poisoned")
            .set_tab_focus_exits_player(true);

        parent
            .append_child(&player.canvas.clone().into())
            .into_js_result()?;

        let mut callstack = None;
        if let Ok(core) = player.core.try_lock() {
            callstack = Some(core.callstack());
        }

        // Create instance.
        let instance = RuffleInstance {
            core: player.core,
            callstack,
            js_player: js_player.clone(),
            canvas: player.canvas.clone(),
            canvas_width: 0, // Initialize canvas width and height to 0 to force an initial canvas resize.
            canvas_height: 0,
            device_pixel_ratio: window.device_pixel_ratio(),
            window: window.clone(),
            animation_handler: None,
            animation_handler_id: None,
            background_tick_mode: false,
            mouse_move_callback: None,
            mouse_enter_callback: None,
            mouse_leave_callback: None,
            mouse_down_callback: None,
            mouse_up_callback: None,
            mouse_wheel_callback: None,
            key_down_callback: None,
            key_up_callback: None,
            paste_callback: None,
            pageshow_callback: None,
            pagehide_callback: None,
            focusin_callback: None,
            focusout_callback: None,
            player_focusout_callback: None,
            pointer_up_callback: None,
            pointer_cancel_callback: None,
            window_blur_callback: None,
            focus_on_press_callback: None,
            webglcontextlost_callback: None,
            timestamp: None,
            has_focus: false,
            forwarded_keys_down: Rc::new(RefCell::new(HashSet::new())),
            trace_observer: player.trace_observer,
            log_subscriber,
            pressed_buttons: vec![],
        };

        // Prevent touch-scrolling on canvas.
        player
            .canvas
            .style()
            .set_property("touch-action", "none")
            .warn_on_error();

        // Register the instance and create the animation frame closure.
        let ruffle = Self::add_instance(instance)?;

        // Keep the shadow container programmatically focusable without
        // creating a second sequential tab stop inside the player.
        parent.set_tab_index(-1);

        let shadow_root = parent.get_root_node().dyn_into::<ShadowRoot>();
        let (focus_target, focus_scope) = match shadow_root {
            Ok(root) => {
                let focus_target = root
                    .host()
                    .dyn_into::<HtmlElement>()
                    .unwrap_or_else(|_| parent.clone());
                let focus_scope = root.unchecked_into::<Node>();
                (focus_target, focus_scope)
            }
            Err(_) => (parent.clone(), parent.clone().into()),
        };
        Self::set_up_focus_management(ruffle, focus_target, focus_scope)?;

        // Create the animation frame closure.
        ruffle.with_instance_mut(|instance| {
            instance.animation_handler = Some(Closure::new(move |timestamp| {
                ruffle.tick(timestamp);
            }));

            // Create mouse move handler.
            instance.mouse_move_callback = Some(JsCallback::register(
                &player.canvas,
                "pointermove",
                false,
                move |js_event: PointerEvent| {
                    let _ = ruffle.with_instance(move |instance| {
                        let event = PlayerEvent::MouseMove {
                            x: js_event.offset_x() * instance.device_pixel_ratio,
                            y: js_event.offset_y() * instance.device_pixel_ratio,
                        };
                        let _ = instance.with_core_mut(|core| {
                            core.handle_event(event);
                        });
                        if instance.has_focus {
                            js_event.prevent_default();
                        }
                    });
                },
            ));

            // Create mouse enter handler.
            instance.mouse_enter_callback = Some(JsCallback::register(
                &player.canvas,
                "pointerenter",
                false,
                move |_js_event: PointerEvent| {
                    let _ = ruffle.with_instance(move |instance| {
                        let _ = instance.with_core_mut(|core| {
                            core.set_mouse_in_stage(true);
                        });
                    });
                },
            ));

            // Create mouse leave handler.
            instance.mouse_leave_callback = Some(JsCallback::register(
                &player.canvas,
                "pointerleave",
                false,
                move |_js_event: PointerEvent| {
                    let _ = ruffle.with_instance(move |instance| {
                        let _ = instance.with_core_mut(|core| {
                            core.set_mouse_in_stage(false);
                            core.handle_event(PlayerEvent::MouseLeave);
                        });
                    });
                },
            ));

            // Create mouse down handler.
            let js_player_callback = js_player.clone();
            instance.mouse_down_callback = Some(JsCallback::register(
                &player.canvas,
                "pointerdown",
                false,
                move |js_event: PointerEvent| {
                    let js_player_callback = js_player_callback.clone();
                    let _ = ruffle.with_instance(move |instance| {
                        if let Some(target) = js_event.current_target() {
                            let _ = target
                                .unchecked_ref::<Element>()
                                .set_pointer_capture(js_event.pointer_id());
                        }
                        let device_pixel_ratio = instance.device_pixel_ratio;
                        let button = match js_event.button() {
                            0 => MouseButton::Left,
                            1 => MouseButton::Middle,
                            2 => MouseButton::Right,
                            _ => MouseButton::Unknown,
                        };
                        let event = PlayerEvent::MouseDown {
                            x: js_event.offset_x() * device_pixel_ratio,
                            y: js_event.offset_y() * device_pixel_ratio,
                            button,
                            // TODO The index should be provided by the browser, not calculated.
                            index: None,
                        };
                        let handled = instance
                            .with_core_mut(|core| core.handle_event(event))
                            .unwrap_or_default();

                        if handled && matches!(button, MouseButton::Right) {
                            js_player_callback.suppress_context_menu();
                        }

                        js_event.prevent_default();
                    });
                },
            ));

            // Create mouse up handler.
            instance.mouse_up_callback = Some(JsCallback::register(
                &player.canvas,
                "pointerup",
                false,
                move |js_event: PointerEvent| {
                    let _ = ruffle.with_instance(|instance| {
                        if let Some(target) = js_event.current_target() {
                            let _ = target
                                .unchecked_ref::<Element>()
                                .release_pointer_capture(js_event.pointer_id());
                        }
                        let event = PlayerEvent::MouseUp {
                            x: js_event.offset_x() * instance.device_pixel_ratio,
                            y: js_event.offset_y() * instance.device_pixel_ratio,
                            button: match js_event.button() {
                                0 => MouseButton::Left,
                                1 => MouseButton::Middle,
                                2 => MouseButton::Right,
                                _ => MouseButton::Unknown,
                            },
                        };
                        let _ = instance.with_core_mut(|core| {
                            core.handle_event(event);
                        });

                        if instance.has_focus {
                            js_event.prevent_default();
                        }
                    });
                },
            ));

            // Create mouse wheel handler.
            instance.mouse_wheel_callback = Some(JsCallback::register(
                &player.canvas,
                "wheel",
                false,
                move |js_event: WheelEvent| {
                    let _ = ruffle.with_instance(|instance| {
                        let delta = match js_event.delta_mode() {
                            WheelEvent::DOM_DELTA_LINE => {
                                MouseWheelDelta::Lines(-js_event.delta_y())
                            }
                            WheelEvent::DOM_DELTA_PIXEL => {
                                MouseWheelDelta::Pixels(-js_event.delta_y())
                            }
                            _ => return,
                        };
                        let _ = instance.with_core_mut(|core| {
                            let scroll_handled =
                                core.handle_event(PlayerEvent::MouseWheel { delta });
                            match config.scrolling_behavior {
                                ScrollingBehavior::Always => {
                                    // Do not prevent scrolling
                                }
                                ScrollingBehavior::Never => {
                                    // Always prevent scrolling
                                    js_event.prevent_default();
                                }
                                ScrollingBehavior::Smart => {
                                    if scroll_handled {
                                        // AVM2 logic
                                        js_event.prevent_default();
                                    }
                                    if core.should_prevent_scrolling() {
                                        // AVM1 logic
                                        js_event.prevent_default();
                                    }
                                }
                            }
                        });
                    });
                },
            ));

            // Create keydown event handler.
            let forwarded_keys_down = instance.forwarded_keys_down.clone();
            instance.key_down_callback = Some(JsCallback::register(
                &window,
                "keydown",
                false,
                move |js_event: Event| {
                    // Ignore plain DOM Events dispatched with key event names.
                    let Ok(js_event) = js_event.dyn_into::<KeyboardEvent>() else {
                        return;
                    };
                    let mut prepare_for_tab_exit = None;
                    let key_identity = (js_event.code(), js_event.location());
                    let _ = ruffle.with_instance(|instance| {
                        let is_tab_key = js_event.key() == "Tab";
                        let movie_is_focused = instance.js_player.is_movie_focused();
                        if instance.has_focus {
                            if is_tab_key
                                && js_event.shift_key()
                                && !js_event.default_prevented()
                                && !movie_is_focused
                                && instance.js_player.is_player_focused()
                                && instance.js_player.is_first_tab_stop_in_player_shadow_root()
                            {
                                // Native controls inside the shadow root are not
                                // movie-focused. Only prepare to leave when this is
                                // the first sequential tab stop in the shadow root.
                                prepare_for_tab_exit = Some(instance.js_player.clone());
                            }

                            // Give visible native overlay buttons their own
                            // sequential Tab stop before resuming SWF traversal.
                            let tab_for_overlay = is_tab_key
                                && !js_event.shift_key()
                                && !js_event.default_prevented()
                                && movie_is_focused
                                && instance.js_player.has_visible_overlay_button();

                            if movie_is_focused && !tab_for_overlay {
                                let mut paste_event = false;
                                let mut tab_event_handled = false;
                                let _ = instance.with_core_mut(|core| {
                                    forwarded_keys_down.borrow_mut().insert(key_identity);
                                    let key = web_input_to_ruffle_key_descriptor(&js_event);
                                    let is_ctrl_cmd = js_event.ctrl_key() || js_event.meta_key();
                                    core.set_shift_key_down(js_event.shift_key());
                                    tab_event_handled =
                                        core.handle_event(PlayerEvent::KeyDown { key });

                                    if let Some(control_code) = web_to_ruffle_text_control(
                                        &js_event.key(),
                                        &js_event.code(),
                                        is_ctrl_cmd,
                                        js_event.shift_key(),
                                    ) {
                                        paste_event = control_code == TextControlCode::Paste;
                                        // The JS paste event fires separately and the clipboard text is not available until then,
                                        // so we need to wait before handling it
                                        if !paste_event {
                                            core.handle_event(PlayerEvent::TextControl {
                                                code: control_code,
                                            });
                                        }
                                    } else if let Some(codepoint) = key.logical_key.character() {
                                        core.handle_event(PlayerEvent::TextInput { codepoint });
                                    }
                                });

                                // The browser's reverse tab traversal from a shadow
                                // descendant is unreliable at the host boundary. Move
                                // focus to the host before allowing its default action.
                                if is_tab_key
                                    && js_event.shift_key()
                                    && !tab_event_handled
                                    && !js_event.default_prevented()
                                {
                                    prepare_for_tab_exit = Some(instance.js_player.clone());
                                }

                                // Don't prevent the JS paste event from firing. Tab is
                                // left to the browser when Flash has no next focus target.
                                if !paste_event && (!is_tab_key || tab_event_handled) {
                                    js_event.prevent_default();
                                }
                            }
                        }
                    });
                    if let Some(js_player) = prepare_for_tab_exit {
                        js_player.prepare_for_tab_exit();
                        js_player.finish_tab_exit(&js_event);
                    }
                },
            ));

            instance.paste_callback = Some(JsCallback::register(
                &window,
                "paste",
                false,
                move |js_event: ClipboardEvent| {
                    let _ = ruffle.with_instance(|instance| {
                        if instance.has_focus && instance.js_player.is_movie_focused() {
                            let _ = instance.with_core_mut(|core| {
                                let clipboard_content =
                                    if let Some(content) = js_event.clipboard_data() {
                                        content.get_data("text/plain").unwrap_or_default()
                                    } else {
                                        String::new()
                                    };
                                <dyn Any>::downcast_mut::<WebUiBackend>(core.ui_mut())
                                    .expect("Web UI backend")
                                    .set_clipboard_content_buffer(clipboard_content);
                                core.handle_event(PlayerEvent::TextControl {
                                    code: TextControlCode::Paste,
                                });
                            });
                            js_event.prevent_default();
                        }
                    });
                },
            ));

            // Create keyup event handler.
            let forwarded_keys_down = instance.forwarded_keys_down.clone();
            instance.key_up_callback = Some(JsCallback::register(
                &window,
                "keyup",
                false,
                move |js_event: Event| {
                    // Ignore plain DOM Events dispatched with key event names.
                    let Ok(js_event) = js_event.dyn_into::<KeyboardEvent>() else {
                        return;
                    };
                    let key_identity = (js_event.code(), js_event.location());
                    let _ = ruffle.with_instance(|instance| {
                        let was_forwarded = forwarded_keys_down.borrow_mut().remove(&key_identity);
                        if instance.has_focus && instance.js_player.is_movie_focused() {
                            let _ = instance.with_core_mut(|core| {
                                // A Shift keydown may have happened before focus entered
                                // the player, so its keyup can be unforwarded. Still
                                // synchronize the modifier state from every focused event.
                                core.set_shift_key_down(js_event.shift_key());
                                if was_forwarded {
                                    let key = web_input_to_ruffle_key_descriptor(&js_event);
                                    core.handle_event(PlayerEvent::KeyUp { key });
                                }
                            });
                            if was_forwarded {
                                js_event.prevent_default();
                            }
                        }
                    });
                },
            ));

            // Create webglcontextlost handler.
            let js_player_callback = js_player.clone();
            instance.webglcontextlost_callback = Some(JsCallback::register(
                &player.canvas,
                "webglcontextlost",
                false,
                move |_js_event: WebGlContextEvent| {
                    INSTANCES.with(|instances| {
                        if instances.borrow().len() >= 8 {
                            let _ = ruffle.remove_instance();
                            js_player_callback.reload_with_canvas_renderer();
                        }
                    });
                },
            ));

            // Create pageshow event handler.
            let js_player_callback = js_player.clone();
            instance.pageshow_callback = Some(JsCallback::register(
                &window,
                "pageshow",
                false,
                move |js_event: PageTransitionEvent| {
                    if js_event.persisted() {
                        js_player_callback.display_restored_from_bfcache_message();
                    }
                },
            ));

            // Create pagehide event handler.
            instance.pagehide_callback = Some(JsCallback::register(
                &window,
                "pagehide",
                false,
                move |_js_event: PageTransitionEvent| {
                    let _ = ruffle.with_core_mut(|core| {
                        core.flush_shared_objects();
                    });
                },
            ));
        })?;

        // Set initial timestamp and do initial tick to start animation loop.
        ruffle.tick(0.0);

        Ok(ruffle)
    }

    /// Mark the instance focused when DOM focus enters the player's focus scope.
    fn focus_gained(ruffle: RuffleHandle) {
        let _ = ruffle.with_instance_mut(|instance| {
            if !instance.has_focus {
                instance.has_focus = true;
                let _ = instance.with_core_mut(|core| {
                    core.handle_event(PlayerEvent::FocusGained);
                });
            }
        });
    }

    fn defer_focus_lost(
        ruffle: RuffleHandle,
        js_player: JavascriptPlayer,
        forwarded_keys_down: Rc<RefCell<HashSet<(String, u32)>>>,
        force: bool,
    ) {
        let callback = Closure::once_into_js(move || {
            if !force && (js_player.is_player_focused() || js_player.is_player_pointer_down()) {
                return;
            }

            forwarded_keys_down.borrow_mut().clear();
            let _ = ruffle.with_instance_mut(|instance| {
                if instance.has_focus {
                    let _ = instance.with_core_mut(|core| {
                        core.handle_event(PlayerEvent::FocusLost);
                    });
                    instance.has_focus = false;
                }
            });
        });
        if let Some(window) = web_sys::window() {
            let _ = window
                .set_timeout_with_callback_and_timeout_and_arguments_0(callback.unchecked_ref(), 0);
        }
    }

    fn defer_pending_focus_lost(
        ruffle: RuffleHandle,
        js_player: JavascriptPlayer,
        forwarded_keys_down: Rc<RefCell<HashSet<(String, u32)>>>,
        focus_loss_pending: &Cell<bool>,
        force: bool,
    ) {
        if focus_loss_pending.replace(false) {
            Self::defer_focus_lost(ruffle, js_player, forwarded_keys_down, force);
        }
    }

    fn set_up_focus_management(
        ruffle: RuffleHandle,
        focus_target: HtmlElement,
        focus_scope: Node,
    ) -> Result<(), RuffleInstanceError> {
        ruffle.with_instance_mut(|instance| {
            let focus_loss_pending = Rc::new(Cell::new(false));
            let focus_loss_pending_for_focusin = focus_loss_pending.clone();
            let focus_scope_clone = focus_scope.clone();
            instance.focusin_callback = Some(JsCallback::register(
                &focus_scope,
                "focusin",
                false,
                move |js_event: FocusEvent| {
                    focus_loss_pending_for_focusin.set(false);
                    let focus_changed_within =
                        if let Some(related_target) = js_event.related_target() {
                            let related_target = related_target.dyn_ref::<Node>();
                            focus_scope_clone.contains(related_target)
                        } else {
                            false
                        };

                    // Focus changes between elements in the movie do not change
                    // player focus. Avoid re-entering the instance while a Flash
                    // key handler is already running.
                    if focus_changed_within {
                        return;
                    }

                    Self::focus_gained(ruffle);
                },
            ));

            let focus_scope_clone = focus_scope.clone();
            let js_player = instance.js_player.clone();
            let forwarded_keys_down = instance.forwarded_keys_down.clone();
            instance.focusout_callback = Some(JsCallback::register(
                &focus_scope,
                "focusout",
                false,
                move |js_event: FocusEvent| {
                    let focus_changed_within = js_player.is_player_pointer_down()
                        || js_player.is_tab_exit_prepared()
                        || if let Some(related_target) = js_event.related_target() {
                            let related_target = related_target.dyn_ref::<Node>();
                            focus_scope_clone.contains(related_target)
                        } else {
                            // Some browsers omit relatedTarget when focus moves
                            // between elements inside the shadow tree.
                            js_player.is_player_focused()
                        };

                    if focus_changed_within {
                        // Keep the SWF focus selection when moving to native
                        // controls in the same shadow tree, but discard keys
                        // whose keyup events will not be sent to the movie.
                        if !js_player.is_tab_exit_prepared()
                            && !js_player.is_movie_focused()
                            && !js_player.is_virtual_keyboard_focused()
                        {
                            forwarded_keys_down.borrow_mut().clear();
                            let _ = ruffle.with_instance_mut(|instance| {
                                let _ = instance.with_core_mut(|core| core.clear_key_state());
                            });
                        }
                    }
                },
            ));

            let js_player = instance.js_player.clone();
            let forwarded_keys_down = instance.forwarded_keys_down.clone();
            let focus_loss_pending_for_focusout = focus_loss_pending.clone();
            instance.player_focusout_callback = Some(JsCallback::register(
                &focus_target,
                "focusout",
                false,
                move |_js_event: FocusEvent| {
                    // Check focus after the browser and any page-level focus traps
                    // have completed this transition.
                    if js_player.is_player_pointer_down() {
                        focus_loss_pending_for_focusout.set(true);
                        return;
                    }

                    Self::defer_focus_lost(
                        ruffle,
                        js_player.clone(),
                        forwarded_keys_down.clone(),
                        false,
                    );
                },
            ));

            if let Some(owner_document) = focus_target.owner_document() {
                let js_player = instance.js_player.clone();
                let forwarded_keys_down = instance.forwarded_keys_down.clone();
                let focus_loss_pending_for_pointer_up = focus_loss_pending.clone();
                instance.pointer_up_callback = Some(JsCallback::register(
                    &owner_document,
                    "pointerup",
                    true,
                    move |_js_event: PointerEvent| {
                        Self::defer_pending_focus_lost(
                            ruffle,
                            js_player.clone(),
                            forwarded_keys_down.clone(),
                            &focus_loss_pending_for_pointer_up,
                            false,
                        );
                    },
                ));

                let js_player = instance.js_player.clone();
                let forwarded_keys_down = instance.forwarded_keys_down.clone();
                let focus_loss_pending_for_pointer_cancel = focus_loss_pending.clone();
                instance.pointer_cancel_callback = Some(JsCallback::register(
                    &owner_document,
                    "pointercancel",
                    true,
                    move |_js_event: PointerEvent| {
                        Self::defer_pending_focus_lost(
                            ruffle,
                            js_player.clone(),
                            forwarded_keys_down.clone(),
                            &focus_loss_pending_for_pointer_cancel,
                            false,
                        );
                    },
                ));

                if let Some(owner_window) = owner_document.default_view() {
                    let forwarded_keys_down = instance.forwarded_keys_down.clone();
                    let focus_loss_pending_for_window_blur = focus_loss_pending;
                    instance.window_blur_callback = Some(JsCallback::register(
                        &owner_window,
                        "blur",
                        false,
                        move |_js_event: Event| {
                            // The browser can blur while Ruffle still owns DOM focus.
                            // Clear key state without resetting the SWF's focus selection,
                            // which remains valid when the browser window regains focus.
                            focus_loss_pending_for_window_blur.set(false);
                            forwarded_keys_down.borrow_mut().clear();
                            let _ = ruffle.with_core_mut(|core| core.clear_key_state());
                        },
                    ));
                }
            }

            let focus_target_clone = focus_target.clone();
            instance.focus_on_press_callback = Some(JsCallback::register(
                &focus_target,
                "pointerdown",
                // We want to set the focus as early as we can.
                true,
                move |_js_event| {
                    let movie_is_focused = ruffle
                        .with_instance(|instance| instance.js_player.is_movie_focused())
                        .unwrap_or_default();
                    if movie_is_focused {
                        return;
                    }

                    // Restore movie focus when the user presses the player after
                    // interacting with a native control in the shadow tree.
                    focus_target_clone.focus().warn_on_error();
                },
            ));

            // The player may receive focus before WASM initialization installs
            // these handlers. Reconcile the current DOM focus so keyboard events
            // are forwarded once the instance becomes ready.
            if !instance.has_focus && instance.js_player.is_movie_focused() {
                instance.has_focus = true;
                let _ = instance.with_core_mut(|core| {
                    core.handle_event(PlayerEvent::FocusGained);
                });
            }
        })?;
        Ok(())
    }

    /// Registers a new Ruffle instance and returns the handle to the instance.
    fn add_instance(instance: RuffleInstance) -> Result<Self, RuffleInstanceError> {
        INSTANCES.try_with(|instances| {
            let mut instances = instances.try_borrow_mut()?;
            let ruffle = instances.insert(RefCell::new(instance));
            Ok(ruffle)
        })?
    }

    /// Unregisters a Ruffle instance, and returns the removed instance.
    fn remove_instance(self) -> Result<RuffleInstance, RuffleInstanceError> {
        INSTANCES.try_with(|instances| {
            let mut instances = instances.try_borrow_mut()?;
            if let Some(instance) = instances.remove(self) {
                Ok(instance.into_inner())
            } else {
                Err(RuffleInstanceError::InstanceNotFound)
            }
        })?
    }

    /// Runs the given function on this Ruffle instance.
    fn with_instance<F, O>(self, f: F) -> Result<O, RuffleInstanceError>
    where
        F: FnOnce(&RuffleInstance) -> O,
    {
        let ret = INSTANCES
            .try_with(|instances| {
                let instances = instances.try_borrow()?;
                if let Some(instance) = instances.get(self) {
                    let instance = instance.try_borrow()?;
                    let _subscriber =
                        tracing::subscriber::set_default(instance.log_subscriber.clone());
                    Ok(f(&instance))
                } else {
                    Err(RuffleInstanceError::InstanceNotFound)
                }
            })
            .map_err(RuffleInstanceError::from)
            .and_then(std::convert::identity);
        if let Err(e) = &ret {
            tracing::error!("{}", e);
        }
        ret
    }

    /// Runs the given function on this Ruffle instance.
    fn with_instance_mut<F, O>(self, f: F) -> Result<O, RuffleInstanceError>
    where
        F: FnOnce(&mut RuffleInstance) -> O,
    {
        let ret = INSTANCES
            .try_with(|instances| {
                let instances = instances.try_borrow()?;
                if let Some(instance) = instances.get(self) {
                    let mut instance = instance.try_borrow_mut()?;
                    let _subscriber =
                        tracing::subscriber::set_default(instance.log_subscriber.clone());
                    Ok(f(&mut instance))
                } else {
                    Err(RuffleInstanceError::InstanceNotFound)
                }
            })
            .map_err(RuffleInstanceError::from)
            .and_then(std::convert::identity);
        if let Err(e) = &ret {
            tracing::error!("{}", e);
        }
        ret
    }

    /// Runs the given function on this instance's `Player`.
    fn with_core<F, O>(self, f: F) -> Result<O, RuffleInstanceError>
    where
        F: FnOnce(&ruffle_core::Player) -> O,
    {
        let ret = INSTANCES
            .try_with(|instances| {
                let instances = instances.try_borrow()?;
                if let Some(instance) = instances.get(self) {
                    let instance = instance.try_borrow()?;
                    let _subscriber =
                        tracing::subscriber::set_default(instance.log_subscriber.clone());
                    // This clone lets us drop the instance borrow to avoid potential double-borrows.
                    let core = instance.core.clone();
                    drop(instance);
                    drop(instances);
                    let core = core
                        .try_lock()
                        .map_err(|_| RuffleInstanceError::TryLockError)?;
                    Ok(f(&core))
                } else {
                    Err(RuffleInstanceError::InstanceNotFound)
                }
            })
            .map_err(RuffleInstanceError::from)
            .and_then(std::convert::identity);
        if let Err(e) = &ret {
            tracing::error!("{}", e);
        }
        ret
    }

    /// Runs the given function on this instance's `Player`.
    fn with_core_mut<F, O>(self, f: F) -> Result<O, RuffleInstanceError>
    where
        F: FnOnce(&mut ruffle_core::Player) -> O,
    {
        let ret = INSTANCES
            .try_with(|instances| {
                let instances = instances.try_borrow()?;
                if let Some(instance) = instances.get(self) {
                    let instance = instance.try_borrow()?;
                    let _subscriber =
                        tracing::subscriber::set_default(instance.log_subscriber.clone());
                    // This clone lets us drop the instance to avoid potential double-borrows.
                    let core = instance.core.clone();
                    drop(instance);
                    drop(instances);
                    let mut core = core
                        .try_lock()
                        .map_err(|_| RuffleInstanceError::TryLockError)?;
                    Ok(f(&mut core))
                } else {
                    Err(RuffleInstanceError::InstanceNotFound)
                }
            })
            .map_err(RuffleInstanceError::from)
            .and_then(std::convert::identity);
        if let Err(e) = &ret {
            tracing::error!("{}", e);
        }
        ret
    }

    fn tick(self, timestamp: f64) {
        let mut dt = 0.0;
        let mut new_dimensions = None;
        let mut gamepad_button_events = Vec::new();
        let _ = self.with_instance_mut(|instance| {
            // Check for canvas resize.
            let canvas_width = instance.canvas.client_width();
            let canvas_height = instance.canvas.client_height();
            let device_pixel_ratio = instance.window.device_pixel_ratio(); // Changes via user zooming.
            if instance.canvas_width != canvas_width
                || instance.canvas_height != canvas_height
                || (instance.device_pixel_ratio - device_pixel_ratio).abs() >= f64::EPSILON
            {
                // If a canvas resizes, its drawing context will get scaled. You must reset
                // the width and height attributes of the canvas element to recreate the context.
                // (NOT the CSS width/height!)
                instance.canvas_width = canvas_width;
                instance.canvas_height = canvas_height;
                instance.device_pixel_ratio = device_pixel_ratio;

                // The actual viewport is scaled by DPI, bigger than CSS pixels.
                let viewport_width = (f64::from(canvas_width) * device_pixel_ratio) as u32;
                let viewport_height = (f64::from(canvas_height) * device_pixel_ratio) as u32;

                new_dimensions = Some((
                    instance.canvas.clone(),
                    viewport_width,
                    viewport_height,
                    device_pixel_ratio,
                ));
            }

            if let Ok(gamepads) = instance.window.navigator().get_gamepads()
                && let Some(gamepad) = gamepads.into_iter().next()
                && let Ok(gamepad) = gamepad.dyn_into::<WebGamepad>()
            {
                let mut pressed_buttons = Vec::new();

                let buttons = gamepad.buttons();
                for (index, button) in buttons.into_iter().enumerate() {
                    let Ok(button) = button.dyn_into::<WebGamepadButton>() else {
                        continue;
                    };

                    if !button.pressed() {
                        continue;
                    }

                    // See https://w3c.github.io/gamepad/#remapping
                    let gamepad_button = match index {
                        0 => GamepadButton::South,
                        1 => GamepadButton::East,
                        2 => GamepadButton::West,
                        3 => GamepadButton::North,
                        12 => GamepadButton::DPadUp,
                        13 => GamepadButton::DPadDown,
                        14 => GamepadButton::DPadLeft,
                        15 => GamepadButton::DPadRight,
                        _ => continue,
                    };

                    pressed_buttons.push(gamepad_button);
                }

                if pressed_buttons != instance.pressed_buttons {
                    for button in pressed_buttons.iter() {
                        if !instance.pressed_buttons.contains(button) {
                            gamepad_button_events
                                .push(PlayerEvent::GamepadButtonDown { button: *button });
                        }
                    }

                    for button in instance.pressed_buttons.iter() {
                        if !pressed_buttons.contains(button) {
                            gamepad_button_events
                                .push(PlayerEvent::GamepadButtonUp { button: *button });
                        }
                    }

                    instance.pressed_buttons = pressed_buttons;
                }
            }

            // Request next animation frame (skipped in background tick mode).
            if !instance.background_tick_mode {
                if let Some(handler) = &instance.animation_handler {
                    let id = instance
                        .window
                        .request_animation_frame(handler.as_ref().unchecked_ref())
                        .unwrap_or_default();
                    instance.animation_handler_id = NonZeroI32::new(id);
                } else {
                    instance.animation_handler_id = None;
                }
            }

            // Calculate the elapsed time since the last tick.
            dt = instance
                .timestamp
                .map_or(0.0, |prev_timestamp| timestamp - prev_timestamp);

            // Store the timestamp of the last tick.
            instance.timestamp = Some(timestamp);
        });

        // Tick the Ruffle core.
        let _ = self.with_core_mut(|core| {
            for event in gamepad_button_events {
                core.handle_event(event);
            }

            if let Some((ref canvas, viewport_width, viewport_height, device_pixel_ratio)) =
                new_dimensions
            {
                canvas.set_width(viewport_width);
                canvas.set_height(viewport_height);

                core.set_viewport_dimensions(ViewportDimensions {
                    width: viewport_width,
                    height: viewport_height,
                    scale_factor: device_pixel_ratio,
                });
            }

            core.tick(FloatDuration::from_millis(dt));

            // Render if the core signals a new frame, or if we resized.
            if core.needs_render() || new_dimensions.is_some() {
                core.render();
            }
        });
    }

    fn on_metadata(self, swf_header: &ruffle_core::swf::HeaderExt) {
        let _ = self.with_instance(|instance| {
            // Convert the background color to an HTML hex color ("#FFFFFF").
            let background_color = swf_header
                .background_color()
                .map(|color| format!("#{:06X}", color.to_rgb()));
            let metadata = MovieMetadata {
                width: swf_header.stage_size().width().to_pixels(),
                height: swf_header.stage_size().height().to_pixels(),
                frame_rate: swf_header.frame_rate().to_f32(),
                num_frames: swf_header.num_frames(),
                uncompressed_len: swf_header.uncompressed_len(),
                swf_version: swf_header.version(),
                background_color,
                is_action_script_3: swf_header.is_action_script_3(),
            };

            if let Ok(value) = serde_wasm_bindgen::to_value(&metadata) {
                instance.js_player.set_metadata(value);
            }
        });
    }
}

impl RuffleInstance {
    #[expect(dead_code)]
    fn with_core<F, O>(&self, f: F) -> Result<O, RuffleInstanceError>
    where
        F: FnOnce(&ruffle_core::Player) -> O,
    {
        let ret = self
            .core
            .try_lock()
            .map(|core| f(&core))
            .map_err(|_| RuffleInstanceError::TryLockError);
        if let Err(e) = &ret {
            tracing::error!("{}", e);
        }
        ret
    }

    fn with_core_mut<F, O>(&self, f: F) -> Result<O, RuffleInstanceError>
    where
        F: FnOnce(&mut ruffle_core::Player) -> O,
    {
        let ret = self
            .core
            .try_lock()
            .map(|mut core| f(&mut core))
            .map_err(|_| RuffleInstanceError::TryLockError);
        if let Err(e) = &ret {
            tracing::error!("{}", e);
        }
        ret
    }
}

impl Drop for RuffleInstance {
    fn drop(&mut self) {
        self.canvas.remove();

        // Stop all audio playing from the instance.
        let _ = self.with_core_mut(|core| {
            core.audio_mut().stop_all_sounds();
            core.flush_shared_objects();
        });

        // Cancel the animation handler, if it's still active.
        if let Some(id) = self.animation_handler_id {
            self.window
                .cancel_animation_frame(id.into())
                .warn_on_error();
        }
    }
}

#[derive(thiserror::Error, Debug)]
pub enum RuffleInstanceError {
    #[error("Unable to access INSTANCES threadlocal")]
    ThreadLocalAccessError(#[from] std::thread::AccessError),
    #[error("Unable to mutably borrow Ruffle instance")]
    CannotBorrow(#[from] std::cell::BorrowError),
    #[error("Unable to borrow Ruffle instance")]
    CannotBorrowMut(#[from] std::cell::BorrowMutError),
    #[error("Unable to lock Ruffle core")]
    TryLockError,
    #[error("Ruffle Instance ID does not exist")]
    InstanceNotFound,
}

fn parse_movie_parameters(input: &JsValue) -> Vec<(String, String)> {
    let mut params = Vec::new();
    if let Ok(keys) = js_sys::Reflect::own_keys(input) {
        for key in keys.values().into_iter().flatten() {
            if let Ok(value) = js_sys::Reflect::get(input, &key)
                && let (Some(key), Some(value)) = (key.as_string(), value.as_string())
            {
                params.push((key, value))
            }
        }
    }
    params
}

#[wasm_bindgen(start)]
fn global_init() {
    // Redirect Log to Tracing
    let _ = tracing_log::LogTracer::builder()
        // wgpu crates are extremely verbose
        .ignore_crate("wgpu_hal")
        .ignore_crate("wgpu_core")
        .init();

    // This is the default, global log subscriber.
    // It should only catch things that aren't attached to a specific Ruffle instance,
    // as they have their own configurable loggers.
    let _ = tracing::subscriber::set_global_default(
        Registry::default().with(WASMLayer::new(
            WASMLayerConfigBuilder::new()
                .set_max_level(tracing::Level::INFO)
                .build(),
        )),
    );

    std::panic::set_hook(Box::new(|info| {
        RUFFLE_GLOBAL_PANIC.call_once(|| {
            console_error_panic_hook::hook(info);
            show_fatal_error(|| JsError::new(&info.to_string()));
        });
    }));

    register_uncaught_wasm_error_handler();

    tracing::info!("Ruffle WASM module has been initialized");
}

/// Shows the error returned by `make_error` on every Ruffle instance.
fn show_fatal_error(make_error: impl Fn() -> JsError) {
    let _ = INSTANCES.try_with(|instances| {
        let mut players = Vec::new();

        // We have to be super cautious to not panic here, and not hold any borrows for
        // longer than we need to.
        // We grab all of the JsPlayers out from the list and release our hold, as they
        // may call back to destroy() - which will mutably borrow instances.

        if let Ok(instances) = instances.try_borrow() {
            for (_, instance) in instances.iter() {
                if let Ok((player, Some(callstack))) = instance
                    .try_borrow()
                    .map(|i| (i.js_player.clone(), i.callstack.clone()))
                {
                    players.push((player, callstack));
                }
            }
        }
        for (player, callstack) in players {
            let error = make_error();

            callstack.avm2(|callstack| {
                let _ =
                    js_sys::Reflect::set(&error, &"avmStack".into(), &callstack.to_string().into());
            });

            player.panic(&error);
        }
    });
}

/// Registers a handler that handles errors thrown out of Ruffle's WASM code
/// that aren't Rust panics, like a stack overflow, as fatal.
///
/// Such an error skips all Rust destructors on its way out, so the player
/// can be left locked. Without this, the first error reported would be a
/// later panic from trying to lock it again, instead of the actual cause.
fn register_uncaught_wasm_error_handler() {
    let Some(window) = web_sys::window() else {
        return;
    };

    let listener = Closure::<dyn FnMut(ErrorEvent)>::new(|event: ErrorEvent| {
        // The error has already left all JavaScript and WASM code at this
        // point, so an instance can only be locked or borrowed if the error
        // was thrown out of Ruffle while it was.
        if !is_any_instance_left_locked() {
            return;
        }

        let error = event
            .error()
            .dyn_into::<JsError>()
            .unwrap_or_else(|_| JsError::new(&event.message()));

        RUFFLE_GLOBAL_PANIC.call_once(|| show_fatal_error(|| error.clone()));
    });

    let _ = window.add_event_listener_with_callback("error", listener.as_ref().unchecked_ref());

    listener.forget();
}

fn is_any_instance_left_locked() -> bool {
    INSTANCES
        .try_with(|instances| {
            let Ok(instances) = instances.try_borrow() else {
                return true;
            };

            instances.values().any(|instance| {
                instance
                    .try_borrow()
                    .map_or(true, |instance| instance.core.try_lock().is_err())
            })
        })
        .unwrap_or(false)
}
