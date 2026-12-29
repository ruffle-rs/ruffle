import type { RuffleHandle, ZipWriter } from "../../../dist/ruffle_web.js";
import {
    AutoPlay,
    BackgroundExecutionMode,
    ContextMenu,
    DataLoadOptions,
    DEFAULT_CONFIG,
    NetworkingAccessMode,
    RenderBackend,
    UnmuteOverlay,
    URLLoadOptions,
    WindowMode,
    BfcacheBehavior,
} from "../../public/config/index.js";
import { MovieMetadata, ReadyState } from "../../public/player/index.js";
import { ruffleShadowTemplate } from "../ui/shadow-template.js";
import { localizeElements, text, textAsParagraphs } from "../i18n.js";
import { swfFileName } from "../../swf-utils.js";
import { isExtension } from "../../current-script.js";
import { buildInfo } from "../../build-info.js";
import { RUFFLE_ORIGIN } from "../constants.js";
import {
    InvalidOptionsError,
    InvalidSwfError,
    LoadBeginError,
    LoadRuffleWasmError,
    LoadSwfError,
} from "../errors.js";
import { showPanicScreen } from "../ui/panic.js";
import { createRuffleBuilder } from "../../load-ruffle.js";
import { lookupElement } from "../register-element.js";
import { configureBuilder } from "../builder.js";

const DIMENSION_REGEX = /^\s*(\d+(\.\d+)?(%)?)/;

let isAudioContextUnmuted = false;

// Safari still requires prefixed fullscreen APIs, see:
// https://developer.mozilla.org/en-US/docs/Web/API/Element/requestFullScreen
// Safari uses alternate capitalization of FullScreen in some older APIs.
declare global {
    interface Document {
        webkitFullscreenEnabled?: boolean;
        webkitFullscreenElement?: boolean;
        webkitExitFullscreen?: () => void;
        webkitCancelFullScreen?: () => void;
    }
    interface Element {
        /**
         * @ignore
         */
        webkitRequestFullscreen?: (options: unknown) => unknown;
        /**
         * @ignore
         */
        webkitRequestFullScreen?: (options: unknown) => unknown;
    }
    interface AudioSession {
        type?: string;
    }
}

/**
 * An item to show in Ruffle's custom context menu.
 */
interface ContextMenuItem {
    /**
     * The text shown to the user.
     */
    text: string;

    /**
     * The function to call when clicked.
     *
     * @param event The mouse event that triggered the click.
     */
    onClick: (event: MouseEvent) => Promise<void>;

    /**
     * Whether this item is clickable.
     *
     * @default true
     */
    enabled?: boolean;

    /**
     * Whether this item has a checkmark next to it.
     * When defined, a checkmark column is shown for all items in the context menu.
     */
    checked?: boolean;
}

/**
 * Converts arbitrary input to an easy to use record object.
 *
 * @param parameters Parameters to sanitize
 * @returns A sanitized map of param name to param value
 */
function sanitizeParameters(
    parameters:
        (URLSearchParams | string | Record<string, string>) | undefined | null,
): Record<string, string> {
    if (parameters === null || parameters === undefined) {
        return {};
    }
    if (!(parameters instanceof URLSearchParams)) {
        parameters = new URLSearchParams(parameters);
    }

    const output: Record<string, string> = {};
    for (const [key, value] of parameters) {
        // Every value must be type of string
        output[key] = value.toString();
    }

    return output;
}

class Point {
    constructor(
        public x: number,
        public y: number,
    ) {}

    distanceTo(other: Point) {
        const dx = other.x - this.x;
        const dy = other.y - this.y;
        return Math.sqrt(dx * dx + dy * dy);
    }
}

/**
 * This is the backing logic behind a HTML "player" element, and bridges the gap to the Rust codebase.
 */
export class InnerPlayer {
    /**
     * Triggered when a movie metadata has been loaded (such as movie width and height).
     *
     * @event RufflePlayer#loadedmetadata
     */
    static LOADED_METADATA = "loadedmetadata";

    /**
     * Triggered when a movie is fully loaded.
     *
     * @event RufflePlayer#loadeddata
     */
    static LOADED_DATA = "loadeddata";

    // The element that contains this player
    public element: HTMLElement;

    private readonly shadow: ShadowRoot;
    private readonly dynamicStyles: HTMLStyleElement;
    private readonly container: HTMLElement;
    private readonly playButton: HTMLElement;
    private readonly unmuteOverlay: HTMLElement;
    private readonly splashScreen: HTMLElement;
    private readonly virtualKeyboard: HTMLInputElement;
    private readonly saveManager: HTMLDivElement;
    private readonly volumeControls: HTMLDivElement;
    private readonly videoModal: HTMLDivElement;
    private readonly hardwareAccelerationModal: HTMLDivElement;
    private readonly clipboardModal: HTMLDivElement;

    private readonly contextMenuOverlay: HTMLElement;
    // Firefox has a read-only "contextMenu" property,
    // so avoid shadowing it.
    private readonly contextMenuElement: HTMLElement;

    // Allows the user to permanently disable the context menu.
    private contextMenuForceDisabled = false;

    // Whether the most recent pointer event was from a touch (or pen).
    private isTouch = false;
    // Whether this device sends contextmenu events.
    // Set to true when a contextmenu event is seen.
    private contextMenuSupported = false;

    // When set to `true`, the next context menu event will
    // not show the context menu.
    private _suppressContextMenu = false;

    // The effective config loaded upon `.load()`.
    public loadedConfig?: URLLoadOptions | DataLoadOptions;

    private swfUrl?: URL;
    private instance: RuffleHandle | null;
    private newZipWriter: (() => ZipWriter) | null;
    private lastActivePlayingState: boolean;

    // Non-null while ticking in the background (BackgroundExecutionMode.MainThread).
    // Uses a ping-pong ack to avoid message queue build-up if the main thread falls behind.
    // Set when the tab is hidden, cleared when it becomes visible again or the player is destroyed.
    private backgroundWorker: Worker | null;

    metadata: MovieMetadata | null;
    _readyState: ReadyState;

    private panicked = false;
    private rendererDebugInfo = "";

    private longPressTimer: ReturnType<typeof setTimeout> | null = null;
    private pointerDownPosition: Point | null = null;
    private pointerMoveMaxDistance = 0;

    private volumeSettings: VolumeControls;
    private readonly debugPlayerInfo: () => string;
    protected readonly onCallbackAvailable: (name: string) => void;
    private readonly onFSCommand: ((command: string, args: string) => void)[] =
        [];

    public constructor(
        element: HTMLElement,
        debugPlayerInfo: () => string,
        onCallbackAvailable: (name: string) => void,
    ) {
        this.element = element;
        this.debugPlayerInfo = debugPlayerInfo;
        this.onCallbackAvailable = onCallbackAvailable;

        this.shadow = this.element.attachShadow({
            mode: "open",
            delegatesFocus: true,
        });
        this.shadow.appendChild(ruffleShadowTemplate.content.cloneNode(true));

        this.dynamicStyles = this.shadow.getElementById(
            "dynamic-styles",
        ) as HTMLStyleElement;
        this.container = this.shadow.getElementById("container")!;
        this.playButton = this.shadow.getElementById("play-button")!;
        this.playButton.addEventListener("click", () => this.play());

        this.unmuteOverlay = this.shadow.getElementById("unmute-overlay")!;
        this.splashScreen = this.shadow.getElementById("splash-screen")!;
        this.virtualKeyboard = this.shadow.getElementById(
            "virtual-keyboard",
        )! as unknown as HTMLInputElement;
        this.virtualKeyboard.addEventListener(
            "input",
            this.virtualKeyboardInput.bind(this),
        );
        this.saveManager = this.shadow.getElementById(
            "save-manager",
        )! as HTMLDivElement;
        this.videoModal = this.shadow.getElementById(
            "video-modal",
        )! as HTMLDivElement;
        this.hardwareAccelerationModal = this.shadow.getElementById(
            "hardware-acceleration-modal",
        )! as HTMLDivElement;
        this.volumeControls = this.shadow.getElementById(
            "volume-controls-modal",
        ) as HTMLDivElement;
        this.clipboardModal = this.shadow.getElementById(
            "clipboard-modal",
        ) as HTMLDivElement;
        this.addModalJavaScript(this.saveManager);
        this.addModalJavaScript(this.volumeControls);
        this.addModalJavaScript(this.videoModal);
        this.addModalJavaScript(this.hardwareAccelerationModal);
        this.addModalJavaScript(this.clipboardModal);

        this.volumeSettings = new VolumeControls(false, 100);
        this.addVolumeControlsJavaScript(this.volumeControls);

        const backupSaves = this.saveManager.querySelector(
            ".modal-button",
        ) as HTMLElement;
        if (backupSaves) {
            backupSaves.addEventListener("click", this.backupSaves.bind(this));
        }

        this.contextMenuOverlay = this.shadow.getElementById(
            "context-menu-overlay",
        )!;
        this.contextMenuElement = this.shadow.getElementById("context-menu")!;
        const preserveMenu = (event: MouseEvent) => {
            event.preventDefault();
            event.stopPropagation();
        };
        this.contextMenuElement.addEventListener("contextmenu", preserveMenu);
        this.contextMenuElement.addEventListener("click", preserveMenu);

        this.localize();
        window.addEventListener("languagechange", () => this.localize());

        document.documentElement.addEventListener(
            "pointerdown",
            this.checkIfTouch.bind(this),
        );
        this.element.addEventListener(
            "contextmenu",
            this.showContextMenu.bind(this),
        );
        this.container.addEventListener(
            "pointerdown",
            this.pointerDown.bind(this),
        );
        this.container.addEventListener(
            "pointermove",
            this.checkLongPressMovement.bind(this),
        );
        this.container.addEventListener(
            "pointerup",
            this.checkLongPress.bind(this),
        );
        this.container.addEventListener(
            "pointercancel",
            this.clearLongPressTimer.bind(this),
        );

        this.element.addEventListener(
            "fullscreenchange",
            this.fullScreenChange.bind(this),
        );
        this.element.addEventListener(
            "webkitfullscreenchange",
            this.fullScreenChange.bind(this),
        );

        this.instance = null;
        this.newZipWriter = null;

        this._readyState = ReadyState.HaveNothing;
        this.metadata = null;

        this.lastActivePlayingState = false;
        this.backgroundWorker = null;
        this.setupTabVisibilityHandling();
    }

    addFSCommandHandler(handler: (command: string, args: string) => void) {
        this.onFSCommand.push(handler);
    }

    public callFSCommand(command: string, args: string): boolean {
        if (this.onFSCommand.length === 0) {
            return false;
        }
        for (const handler of this.onFSCommand) {
            handler(command, args);
        }
        return true;
    }

    /**
     * Any configuration that should apply to this specific player.
     * This will be defaulted with any global configuration.
     */
    config: URLLoadOptions | DataLoadOptions | object = {};

    /**
     * Add functions to open and close a modal.
     *
     * @param modalElement The element containing the modal.
     */
    private addModalJavaScript(modalElement: HTMLDivElement): void {
        const videoHolder = modalElement.querySelector("#video-holder");
        const hideModal = () => {
            modalElement.classList.add("hidden");
            if (videoHolder) {
                videoHolder.textContent = "";
            }
        };

        modalElement.parentNode!.addEventListener("click", hideModal);
        const modalArea = modalElement.querySelector(".modal-area");
        if (modalArea) {
            modalArea.addEventListener("click", (event) =>
                event.stopPropagation(),
            );
        }
        const closeModal = modalElement.querySelector(".close-modal");
        if (closeModal) {
            closeModal.addEventListener("click", hideModal);
        }
    }

    /**
     * Add the volume control texts, set the controls to the current settings and
     * add event listeners to update the settings and controls when being changed.
     *
     * @param volumeControlsModal The element containing the volume controls modal.
     */
    private addVolumeControlsJavaScript(
        volumeControlsModal: HTMLDivElement,
    ): void {
        const volumeMuteCheckbox = volumeControlsModal.querySelector(
            "#mute-checkbox",
        ) as HTMLInputElement;
        const volumeMuteIcon = volumeControlsModal.querySelector(
            "#volume-mute",
        ) as HTMLLabelElement;
        const volumeIcons = [
            volumeControlsModal.querySelector(
                "#volume-min",
            ) as HTMLLabelElement,
            volumeControlsModal.querySelector(
                "#volume-mid",
            ) as HTMLLabelElement,
            volumeControlsModal.querySelector(
                "#volume-max",
            ) as HTMLLabelElement,
        ];
        const volumeSlider = volumeControlsModal.querySelector(
            "#volume-slider",
        ) as HTMLInputElement;
        const volumeSliderText = volumeControlsModal.querySelector(
            "#volume-slider-text",
        ) as HTMLSpanElement;

        const setVolumeIcon = () => {
            if (this.volumeSettings.isMuted) {
                volumeMuteIcon.style.display = "inline";
                volumeIcons.forEach((icon) => {
                    icon.style.display = "none";
                });
            } else {
                volumeMuteIcon.style.display = "none";
                const iconIndex = Math.round(this.volumeSettings.volume / 50);
                volumeIcons.forEach((icon, i) => {
                    icon.style.display = i === iconIndex ? "inline" : "none";
                });
            }
        };

        // Set the controls to the current settings.
        volumeMuteCheckbox.checked = this.volumeSettings.isMuted;
        volumeSlider.disabled = volumeMuteCheckbox.checked;
        volumeSlider.valueAsNumber = this.volumeSettings.volume;
        volumeSliderText.textContent = volumeSlider.value + "%";
        setVolumeIcon();

        // Add event listeners to update the settings and controls.
        volumeMuteCheckbox.addEventListener("change", () => {
            volumeSlider.disabled = volumeMuteCheckbox.checked;
            this.volumeSettings.isMuted = volumeMuteCheckbox.checked;
            this.instance?.set_volume(this.volumeSettings.get_volume());
            setVolumeIcon();
        });
        volumeSlider.addEventListener("input", () => {
            volumeSliderText.textContent = volumeSlider.value + "%";
            this.volumeSettings.volume = volumeSlider.valueAsNumber;
            this.instance?.set_volume(this.volumeSettings.get_volume());
            setVolumeIcon();
        });
    }

    /**
     * Updates the parts of the UI which depend on the user's preferred
     * languages.
     *
     * This is called again whenever the preferred languages change.
     */
    private localize(): void {
        localizeElements(this.shadow);
        this.contextMenuElement.dir = detectBrowserDirection();
    }

    /**
     * Sets up an event listener for tab visibility changes, responding
     * according to the configured {@link BackgroundExecutionMode}.
     *
     * See: https://developer.mozilla.org/en-US/docs/Web/API/Page_Visibility_API
     * @ignore
     * @internal
     */
    private setupTabVisibilityHandling(): void {
        document.addEventListener("visibilitychange", () => {
            if (!this.instance) {
                return;
            }
            const mode =
                this.loadedConfig?.backgroundExecutionMode ??
                BackgroundExecutionMode.None;
            if (document.hidden) {
                this.lastActivePlayingState = this.instance.is_playing();
                if (mode === BackgroundExecutionMode.MainThread) {
                    this.instance.enable_background_tick_mode();
                    if (this.lastActivePlayingState) {
                        this.startBackgroundTick();
                    }
                } else {
                    this.instance.pause();
                }
            } else {
                if (mode === BackgroundExecutionMode.MainThread) {
                    this.stopBackgroundTick();
                    this.instance.restart_animation_loop();
                }
                if (this.lastActivePlayingState) {
                    this.instance.play();
                }
                // Browsers may auto-suspend AudioContext in background tabs.
                this.instance.audio_context()?.resume();
            }
        });
    }

    /**
     * Starts a background tick loop while the tab is hidden.
     */
    private startBackgroundTick(): void {
        const intervalMs = 1000 / (this.metadata?.frameRate || 24);

        // intervalMs is always a number (dividing 1000 by anything yields a number
        // or NaN), so no code injection via the template literal is possible.
        const workerCode = `
            const intervalMs = ${intervalMs};
            self.onmessage = () => {
                setTimeout(() => self.postMessage("tick"), intervalMs);
            };
            setTimeout(() => self.postMessage("tick"), intervalMs);
        `;

        try {
            const blob = new Blob([workerCode], {
                type: "application/javascript",
            });
            const workerUrl = URL.createObjectURL(blob);
            const worker = new Worker(workerUrl);
            URL.revokeObjectURL(workerUrl);

            this.backgroundWorker = worker;
            worker.onmessage = () => {
                if (this.backgroundWorker === worker) {
                    this.instance?.tick_for_background(performance.now());
                    worker.postMessage("ack");
                }
            };
        } catch (e) {
            console.warn("Unable to create background Worker:", e);
            this.instance?.pause();
        }
    }

    /**
     * Stops the background tick loop and releases any held resources.
     */
    private stopBackgroundTick(): void {
        this.backgroundWorker?.terminate();
        this.backgroundWorker = null;
    }

    /**
     * Updates the internal shadow DOM to reflect any set attributes from
     * this element.
     */
    updateStyles(): void {
        if (this.dynamicStyles.sheet) {
            if (this.dynamicStyles.sheet.cssRules) {
                for (
                    let i = this.dynamicStyles.sheet.cssRules.length - 1;
                    i >= 0;
                    i--
                ) {
                    this.dynamicStyles.sheet.deleteRule(i);
                }
            }

            const alignAttr = this.element.attributes.getNamedItem("align");
            if (alignAttr !== undefined && alignAttr !== null) {
                const alignValue = alignAttr.value.toLowerCase();

                const alignCSS = (() => {
                    // Blink: https://source.chromium.org/chromium/chromium/src/+/42e06bc6:third_party/blink/renderer/core/html/html_element.cc;l=1062-1083
                    // WebKit: https://github.com/WebKit/WebKit/blob/f6b6c1d/Source/WebCore/html/HTMLElement.cpp#L592-L611
                    // Gecko: https://github.com/mozilla/gecko-dev/blob/0383ce6/dom/html/nsGenericHTMLElement.cpp#L1326-L1341
                    // Gecko (cont): https://github.com/mozilla/gecko-dev/blob/0383ce6/dom/html/nsGenericHTMLElement.cpp#L1557-L1561
                    switch (alignValue) {
                        case "right":
                            return "vertical-align: top; float: right;";
                        case "left":
                            return "vertical-align: top; float: left;";
                        case "bottom":
                            return "vertical-align: baseline;";
                        case "top":
                            return "vertical-align: top;";
                        case "center":
                            return "vertical-align: middle; vertical-align: -moz-middle-with-baseline;";
                        case "middle":
                            return "vertical-align: middle; vertical-align: -webkit-baseline-middle; vertical-align: -moz-middle-with-baseline;";
                        case "absbottom":
                            return "vertical-align: bottom;";
                        case "absmiddle":
                        case "abscenter":
                            return "vertical-align: middle;";
                        case "texttop":
                            return "vertical-align: text-top;";
                        default:
                            return "";
                    }
                })();

                if (alignCSS) {
                    this.dynamicStyles.sheet.insertRule(
                        `:host { ${alignCSS} }`,
                    );
                }
            }

            const widthAttr = this.element.attributes.getNamedItem("width");
            if (widthAttr !== undefined && widthAttr !== null) {
                const width = InnerPlayer.htmlDimensionToCssDimension(
                    widthAttr.value,
                );
                if (width !== null) {
                    this.dynamicStyles.sheet.insertRule(
                        `:host { width: ${width}; }`,
                    );
                }
            }

            const heightAttr = this.element.attributes.getNamedItem("height");
            if (heightAttr !== undefined && heightAttr !== null) {
                const height = InnerPlayer.htmlDimensionToCssDimension(
                    heightAttr.value,
                );
                if (height !== null) {
                    this.dynamicStyles.sheet.insertRule(
                        `:host { height: ${height}; }`,
                    );
                }
            }
        }
    }

    /**
     * Determine if this element is the fallback content of another Ruffle
     * player.
     *
     * This heuristic assumes Ruffle objects will never use their fallback
     * content. If this changes, then this code also needs to change.
     *
     * @private
     */
    private isUnusedFallbackObject(): boolean {
        const element = lookupElement("ruffle-object");

        if (element !== null) {
            let parent = this.element.parentNode;
            while (parent !== document && parent !== null) {
                if (parent.nodeName === element.name) {
                    return true;
                }

                parent = parent.parentNode;
            }
        }

        return false;
    }

    /**
     * Ensure a fresh Ruffle instance is ready on this player before continuing.
     *
     * @throws Any exceptions generated by loading Ruffle Core will be logged
     * and passed on.
     *
     * @private
     */
    private async ensureFreshInstance(): Promise<void> {
        this.destroy();

        if (
            this.loadedConfig &&
            this.loadedConfig.splashScreen !== false &&
            this.loadedConfig.preloader !== false
        ) {
            this.showSplashScreen();
        }
        if (this.loadedConfig && this.loadedConfig.preloader === false) {
            console.warn(
                "The configuration option preloader has been replaced with splashScreen. If you own this website, please update the configuration.",
            );
        }
        if (
            this.loadedConfig &&
            this.loadedConfig.maxExecutionDuration &&
            typeof this.loadedConfig.maxExecutionDuration !== "number"
        ) {
            console.warn(
                "Configuration: An obsolete format for duration for 'maxExecutionDuration' was used, " +
                    "please use a single number indicating seconds instead. For instance '15' instead of " +
                    "'{secs: 15, nanos: 0}'.",
            );
        }
        if (
            this.loadedConfig &&
            typeof this.loadedConfig.contextMenu === "boolean"
        ) {
            console.warn(
                'The configuration option contextMenu no longer takes a boolean. Use "on", "off", or "rightClickOnly".',
            );
        }

        const [builder, zipWriterClass] = await createRuffleBuilder(
            this.onRuffleDownloadProgress.bind(this),
        ).catch((e) => {
            console.error(`Serious error loading Ruffle: ${e}`);
            const error = new LoadRuffleWasmError(e);
            this.panic(error);
            throw error;
        });
        this.newZipWriter = zipWriterClass;
        configureBuilder(builder, this.loadedConfig || {});
        builder.setVolume(this.volumeSettings.get_volume());

        if (this.loadedConfig?.fontSources) {
            for (const url of this.loadedConfig.fontSources) {
                try {
                    const response = await fetch(url);
                    builder.addFont(
                        url,
                        new Uint8Array(await response.arrayBuffer()),
                    );
                } catch (error) {
                    console.warn(
                        `Couldn't download font source from ${url}`,
                        error,
                    );
                }
            }
        }

        for (const key in this.loadedConfig?.defaultFonts) {
            const names = (
                this.loadedConfig.defaultFonts as {
                    [key: string]: Array<string>;
                }
            )[key];
            if (names) {
                builder.setDefaultFont(key, names);
            }
        }

        this.instance = await builder.build(this.container, this).catch((e) => {
            console.error(`Serious error loading Ruffle: ${e}`);
            this.panic(e);
            throw e;
        });

        this.rendererDebugInfo = this.instance!.renderer_debug_info();

        if (this.rendererDebugInfo.includes("Adapter Device Type: Cpu")) {
            this.container.addEventListener(
                "mouseover",
                this.openHardwareAccelerationModal.bind(this),
                {
                    once: true,
                },
            );
        }

        const actuallyUsedRendererName = this.instance!.renderer_name();
        const constructor = this.instance!.constructor as typeof RuffleHandle;

        console.log(
            "%c" +
                "New Ruffle instance created (Version: " +
                buildInfo.versionName +
                " | WebAssembly extensions: " +
                (constructor.is_wasm_simd_used() ? "ON" : "OFF") +
                " | Used renderer: " +
                (actuallyUsedRendererName ?? "") +
                ")",
            "background: #37528C; color: #FFAD33",
        );

        // In Firefox, AudioContext.state is always "suspended" when the object has just been created.
        // It may change by itself to "running" some milliseconds later. So we need to wait a little
        // bit before checking if autoplay is supported and applying the instance config.
        if (this.audioState() !== "running") {
            this.container.style.visibility = "hidden";
            await new Promise<void>((resolve) => {
                window.setTimeout(() => {
                    resolve();
                }, 200);
            });
            this.container.style.visibility = "";
        }

        this.unmuteAudioContext();

        // Treat invalid values as `AutoPlay.Auto`.
        if (
            !this.loadedConfig ||
            this.loadedConfig.autoplay === AutoPlay.On ||
            (this.loadedConfig.autoplay !== AutoPlay.Off &&
                this.audioState() === "running")
        ) {
            this.play();

            if (this.audioState() !== "running") {
                // Treat invalid values as `UnmuteOverlay.Visible`.
                if (
                    !this.loadedConfig ||
                    this.loadedConfig.unmuteOverlay !== UnmuteOverlay.Hidden
                ) {
                    this.unmuteOverlay.style.display = "block";
                }

                this.container.addEventListener(
                    "click",
                    this.unmuteOverlayClicked.bind(this),
                    {
                        once: true,
                    },
                );

                const audioContext = this.instance?.audio_context();
                if (audioContext) {
                    audioContext.onstatechange = () => {
                        if (audioContext.state === "running") {
                            this.unmuteOverlayClicked();
                        }
                        audioContext.onstatechange = null;
                    };
                }
            }
        } else {
            this.playButton.style.display = "block";
        }
    }

    /**
     * Uploads the splash screen progress bar.
     *
     * @param bytesLoaded The size of the Ruffle WebAssembly file downloaded so far.
     * @param bytesTotal The total size of the Ruffle WebAssembly file.
     */
    private onRuffleDownloadProgress(bytesLoaded: number, bytesTotal: number) {
        const loadBar = this.splashScreen.querySelector(
            ".loadbar-inner",
        ) as HTMLElement;
        const outerLoadbar = this.splashScreen.querySelector(
            ".loadbar",
        ) as HTMLElement;
        if (Number.isNaN(bytesTotal)) {
            if (outerLoadbar) {
                outerLoadbar.style.display = "none";
            }
        } else {
            loadBar.style.width = `${100.0 * (bytesLoaded / bytesTotal)}%`;
        }
    }

    /**
     * Destroys the currently running instance of Ruffle.
     */
    destroy(): void {
        if (this.instance) {
            this.stopBackgroundTick();
            this.instance.destroy();
            this.instance = null;
            this.metadata = null;
            this._readyState = ReadyState.HaveNothing;
            console.log("Ruffle instance destroyed.");
        }
    }

    private checkOptions(
        options: string | URLLoadOptions | DataLoadOptions,
    ): URLLoadOptions | DataLoadOptions {
        if (typeof options === "string") {
            return { url: options };
        }

        const check: (
            condition: boolean,
            message: string,
        ) => asserts condition = (condition, message) => {
            if (!condition) {
                const error = new InvalidOptionsError(message);
                this.panic(error);
                throw error;
            }
        };
        check(
            options !== null && typeof options === "object",
            "Argument 0 must be a string or object",
        );
        check(
            "url" in options || "data" in options,
            "Argument 0 must contain a `url` or `data` key",
        );
        check(
            !("url" in options) || typeof options.url === "string",
            "`url` must be a string",
        );
        return options;
    }

    /**
     * Reloads the player, as if you called {@link RufflePlayer.load} with the same config as the last time it was called.
     *
     * If this player has never been loaded, this method will return an error.
     */
    async reload(): Promise<void> {
        if (this.loadedConfig) {
            await this.load(this.loadedConfig);
        } else {
            throw new Error("Cannot reload if load wasn't first called");
        }
    }

    /**
     * Reloads the player, as if you called {@link RufflePlayer.load} with the same config as the last time it was called, but setting the preferredRenderer to "canvas".
     *
     * If this player has never been loaded, this method will return an error.
     * If this player was already trying to use the canvas render, this method will panic.
     */
    protected async reloadWithCanvasRenderer(): Promise<void> {
        if (
            this.loadedConfig &&
            this.loadedConfig.preferredRenderer !== RenderBackend.Canvas
        ) {
            const combinedOptions = {
                ...this.loadedConfig,
                preferredRenderer: RenderBackend.Canvas,
            };
            await this.load(combinedOptions);
        } else if (this.loadedConfig) {
            this.panic(new Error(text("error-canvas-reload")));
        } else {
            throw new Error("Cannot reload if load wasn't first called");
        }
    }

    /**
     * Loads a specified movie into this player.
     *
     * This will replace any existing movie that may be playing.
     *
     * @param options One of the following:
     * - A URL, passed as a string, which will load a URL with default options.
     * - A [[URLLoadOptions]] object, to load a URL with options.
     * - A [[DataLoadOptions]] object, to load data with options.
     * The options, if provided, must only contain values provided for this specific movie.
     * They must not contain any default values, since those would overwrite other configuration
     * settings with a lower priority (e.g. the general RufflePlayer config).
     * @param isPolyfillElement Whether the element is a polyfilled Flash element or not.
     * This is used to determine a default value of the configuration.
     *
     * The options will be defaulted by the [[config]] field, which itself
     * is defaulted by a global `window.RufflePlayer.config`.
     */
    async load(
        options: string | URLLoadOptions | DataLoadOptions,
        isPolyfillElement: boolean = false,
    ): Promise<void> {
        options = this.checkOptions(options);

        if (!this.element.isConnected || this.isUnusedFallbackObject()) {
            console.warn(
                "Ignoring attempt to play a disconnected or suspended Ruffle element",
            );
            return;
        }

        if (isFallbackElement(this.element)) {
            // Silently fail on attempt to play a Ruffle element inside a specific node.
            return;
        }

        try {
            this.loadedConfig = {
                ...DEFAULT_CONFIG,
                // The default allowScriptAccess value for polyfilled elements is samedomain.
                ...(isPolyfillElement && "url" in options
                    ? {
                          allowScriptAccess: parseAllowScriptAccess(
                              "samedomain",
                              options.url,
                          )!,
                      }
                    : {}),
                ...(window.RufflePlayer?.config ?? {}),
                ...this.config,
                ...options,
            };

            // Pre-emptively set background color of container while Ruffle/SWF loads.
            if (
                this.loadedConfig.backgroundColor &&
                this.loadedConfig.wmode !== WindowMode.Transparent
            ) {
                this.container.style.backgroundColor =
                    this.loadedConfig.backgroundColor;
            }

            await this.ensureFreshInstance();

            if ("url" in options) {
                console.log(`Loading SWF file ${options.url}`);
                this.swfUrl = new URL(options.url, document.baseURI);

                this.instance!.stream_from(
                    this.swfUrl.href,
                    sanitizeParameters(options.parameters),
                );
            } else if ("data" in options) {
                console.log("Loading SWF data");
                delete this.swfUrl;
                this.instance!.load_data(
                    new Uint8Array(options.data),
                    sanitizeParameters(options.parameters),
                    options.swfFileName || "movie.swf",
                );
            }
        } catch (e) {
            console.error(`Serious error occurred loading SWF file: ${e}`);
            const err = new LoadBeginError(e as string);
            this.panic(err);
            throw err;
        }
    }

    /**
     * Plays or resumes the movie.
     */
    play(): void {
        if (this.instance) {
            this.instance.play();
            this.playButton.style.display = "none";
        }
    }

    /**
     * Whether this player is currently playing.
     *
     * @returns True if this player is playing, false if it's paused or hasn't started yet.
     */
    get isPlaying(): boolean {
        if (this.instance) {
            return this.instance.is_playing();
        }
        return false;
    }

    /**
     * Returns the master volume of the player.
     *
     * The volume is linear and not adapted for logarithmic hearing.
     *
     * @returns The volume. 1.0 is 100% volume.
     */
    get volume(): number {
        if (this.instance) {
            return this.instance.volume();
        }
        return 1.0;
    }

    /**
     * Sets the master volume of the player.
     *
     * The volume should be linear and not adapted for logarithmic hearing.
     *
     * @param value The volume. 1.0 is 100% volume.
     */
    set volume(value: number) {
        if (this.instance) {
            this.instance.set_volume(value);
        }
    }

    /**
     * Checks if this player is allowed to be fullscreen by the browser.
     *
     * @returns True if you may call [[enterFullscreen]].
     */
    get fullscreenEnabled(): boolean {
        return !!(
            document.fullscreenEnabled || document.webkitFullscreenEnabled
        );
    }

    /**
     * Checks if this player is currently fullscreen inside the browser.
     *
     * @returns True if it is fullscreen.
     */
    get isFullscreen(): boolean {
        return (
            (document.fullscreenElement || document.webkitFullscreenElement) ===
            this.element
        );
    }

    /**
     * Exported function that requests the browser to change the fullscreen state if
     * it is allowed.
     *
     * @param isFull Whether to set to fullscreen or return to normal.
     */
    setFullscreen(isFull: boolean): void {
        if (this.fullscreenEnabled && isFull !== this.isFullscreen) {
            if (isFull) {
                this.enterFullscreen();
            } else {
                this.exitFullscreen();
            }
        }
    }

    /**
     * Requests the browser to make this player fullscreen.
     *
     * This is not guaranteed to succeed, please check [[fullscreenEnabled]] first.
     */
    enterFullscreen(): void {
        const options: FullscreenOptions = {
            navigationUI: "hide",
        };
        if (this.element.requestFullscreen) {
            this.element.requestFullscreen(options);
        } else if (this.element.webkitRequestFullscreen) {
            this.element.webkitRequestFullscreen(options);
        } else if (this.element.webkitRequestFullScreen) {
            this.element.webkitRequestFullScreen(options);
        }
    }

    /**
     * Requests the browser to no longer make this player fullscreen.
     */
    exitFullscreen(): void {
        if (document.exitFullscreen) {
            document.exitFullscreen();
        } else if (document.webkitExitFullscreen) {
            document.webkitExitFullscreen();
        } else if (document.webkitCancelFullScreen) {
            document.webkitCancelFullScreen();
        }
    }

    /**
     * Called when entering / leaving fullscreen.
     */
    private fullScreenChange(): void {
        // If fullScreenAspectRatio is specified, lock orientation in fullscreen mode if supported
        if (
            this.isFullscreen &&
            screen.orientation &&
            typeof screen.orientation.lock === "function"
        ) {
            // TODO (danielhjacobs): If playerRuntime is "air", instead of just checking the loadedConfig fullScreenAspectRatio,
            // when Ruffle loads the fullScreenAspectRatio should be applied by `Stage.setAspectRatio`,
            // This code should check the current Stage aspect ratio, including if it was later changed.
            // Note: "any" is not documented as a supported embed attribute, but it is documented for `Stage.setAspectRatio`.
            const fullScreenAspectRatio =
                this.loadedConfig?.fullScreenAspectRatio?.toLowerCase() ?? "";
            if (
                ["portrait", "landscape", "any"].includes(fullScreenAspectRatio)
            ) {
                screen.orientation
                    .lock(fullScreenAspectRatio as OrientationLockType)
                    .catch(() => {});
            }
        } else {
            try {
                screen.orientation.unlock();
            } catch {
                // Ignored: not all browsers support orientation unlocking
            }
        }
        this.instance?.set_fullscreen(this.isFullscreen);
    }

    private checkIfTouch(event: PointerEvent): void {
        this.isTouch =
            event.pointerType === "touch" || event.pointerType === "pen";
    }

    /**
     * Confirm reload or delete of save file.
     *
     * @param solKey The key of the SOL file.
     * @param b64SolData The base-64 encoded SOL string.
     * @param replace Whether to replace or delete the save file.
     */
    private confirmReloadSave(
        solKey: string,
        b64SolData: string,
        replace: boolean,
    ): void {
        if (isB64SOL(b64SolData)) {
            if (localStorage[solKey]) {
                if (!replace) {
                    const confirmDelete = confirm(text("save-delete-prompt"));
                    if (!confirmDelete) {
                        return;
                    }
                }
                const swfPath = this.swfUrl ? this.swfUrl.pathname : "";
                const swfHost = this.swfUrl
                    ? this.swfUrl.hostname
                    : document.location.hostname;
                const savePath = solKey.split("/").slice(1, -1).join("/");
                if (swfPath.includes(savePath) && solKey.startsWith(swfHost)) {
                    const confirmReload = confirm(
                        text("save-reload-prompt", {
                            action: replace ? "replace" : "delete",
                        }),
                    );
                    if (confirmReload && this.loadedConfig) {
                        this.destroy();
                        if (replace) {
                            localStorage.setItem(solKey, b64SolData);
                        } else {
                            localStorage.removeItem(solKey);
                        }
                        this.reload();
                        this.populateSaves();
                        this.saveManager.classList.add("hidden");
                    }
                    return;
                }
                if (replace) {
                    localStorage.setItem(solKey, b64SolData);
                } else {
                    localStorage.removeItem(solKey);
                }
                this.populateSaves();
                this.saveManager.classList.add("hidden");
            }
        }
    }

    /**
     * Replace save from SOL file.
     *
     * @param event The change event fired.
     * @param solKey The localStorage save file key.
     */
    private replaceSOL(event: Event, solKey: string): void {
        const fileInput = event.target as HTMLInputElement;
        const reader = new FileReader();
        reader.addEventListener("load", () => {
            if (reader.result && typeof reader.result === "string") {
                const b64Regex = new RegExp("data:.*;base64,");
                const b64SolData = reader.result.replace(b64Regex, "");
                this.confirmReloadSave(solKey, b64SolData, true);
            }
        });
        if (
            fileInput &&
            fileInput.files &&
            fileInput.files.length > 0 &&
            fileInput.files[0]
        ) {
            reader.readAsDataURL(fileInput.files[0]);
        }
    }

    /**
     * Check if there are any saves.
     *
     * @returns True if there is at least one save.
     */
    private checkSaves(): boolean {
        if (!this.saveManager.querySelector("#local-saves")) {
            return false;
        }
        try {
            if (localStorage === null) {
                return false;
            }
        } catch (_e: unknown) {
            return false;
        }
        return Object.keys(localStorage).some((key) => {
            const solName = key.split("/").pop();
            const solData = localStorage.getItem(key);
            return solName && solData && isB64SOL(solData);
        });
    }

    /**
     * Delete local save.
     *
     * @param key The key to remove from local storage.
     */
    private deleteSave(key: string): void {
        const b64SolData = localStorage.getItem(key);
        if (b64SolData) {
            this.confirmReloadSave(key, b64SolData, false);
        }
    }

    private SaveRow = ({
        rowKey,
        solName,
        solData,
    }: {
        rowKey: string;
        solName: string;
        solData: string;
    }) => {
        return (
            <tr>
                <td title={rowKey}>{solName}</td>
                <td>
                    <span
                        class="save-option"
                        id="download-save"
                        title={text("save-download")}
                        onClick={() =>
                            saveFile(
                                base64ToBlob(
                                    solData,
                                    "application/octet-stream",
                                ),
                                solName + ".sol",
                            )
                        }
                    ></span>
                </td>
                <td>
                    <input
                        type="file"
                        accept=".sol"
                        class="replace-save"
                        id={"replace-save-" + rowKey}
                        onChange={(ev) => this.replaceSOL(ev, rowKey)}
                    />
                    <label
                        for={"replace-save-" + rowKey}
                        class="save-option"
                        id="replace-save"
                        title={text("save-replace")}
                    ></label>
                </td>
                <td>
                    <span
                        class="save-option"
                        id="delete-save"
                        title={text("save-delete")}
                        onClick={() => this.deleteSave(rowKey)}
                    ></span>
                </td>
            </tr>
        );
    };

    /**
     * Puts the local save SOL file keys in a table.
     */
    private populateSaves(): void {
        if (!this.checkSaves()) {
            return;
        }
        const saveTable = this.saveManager.querySelector("#local-saves")!;
        saveTable.textContent = "";
        Object.keys(localStorage).forEach((key) => {
            const solName = key.split("/").pop();
            const solData = localStorage.getItem(key);
            if (solName && solData && isB64SOL(solData)) {
                saveTable.appendChild(
                    <this.SaveRow
                        rowKey={key}
                        solName={solName}
                        solData={solData}
                    />,
                );
            }
        });
    }

    /**
     * Gets the local save information as SOL files and downloads them as a single ZIP file.
     */
    private async backupSaves(): Promise<void> {
        const zip = this.newZipWriter!();
        const duplicateNames: string[] = [];
        Object.keys(localStorage).forEach((key) => {
            let solName = String(key.split("/").pop());
            const solData = localStorage.getItem(key);
            if (solData && isB64SOL(solData)) {
                const array = base64ToArray(solData);
                const duplicate = duplicateNames.filter(
                    (value) => value === solName,
                ).length;
                duplicateNames.push(solName);
                if (duplicate > 0) {
                    solName += ` (${duplicate + 1})`;
                }
                zip.addFile(solName + ".sol", array);
            }
        });
        const blob = new Blob([zip.save() as Uint8Array<ArrayBuffer>], {
            type: "application/zip",
        });
        saveFile(blob, "saves.zip");
    }

    /**
     * Opens the hardware acceleration info modal.
     */
    private openHardwareAccelerationModal(): void {
        this.hardwareAccelerationModal.classList.remove("hidden");
    }

    /**
     * Opens the save manager.
     */
    private async openSaveManager(): Promise<void> {
        this.populateSaves();
        this.saveManager.classList.remove("hidden");
    }

    /**
     * Opens the volume controls.
     */
    private openVolumeControls(): void {
        this.volumeControls.classList.remove("hidden");
    }

    /**
     * Fetches the loaded SWF and downloads it.
     */
    async downloadSwf(): Promise<void> {
        try {
            if (this.swfUrl) {
                console.log("Downloading SWF: " + this.swfUrl);
                const response = await fetch(this.swfUrl.href);
                if (!response.ok) {
                    console.error("SWF download failed");
                    return;
                }
                const blob = await response.blob();
                saveFile(blob, swfFileName(this.swfUrl));
            } else {
                console.error("SWF download failed");
            }
        } catch (_err) {
            console.error("SWF download failed");
        }
    }

    private virtualKeyboardInput() {
        const input = this.virtualKeyboard;
        const string = input.value;
        for (const char of string) {
            for (const eventType of ["keydown", "keyup"]) {
                this.element.dispatchEvent(
                    new KeyboardEvent(eventType, {
                        key: char,
                        bubbles: true,
                    }),
                );
            }
        }
        input.value = "";
    }

    protected openVirtualKeyboard(): void {
        // Virtual keyboard is opened/closed synchronously from core,
        // and opening/closing it is basically dispatching
        // focus events (which may also be dispatched to the player).
        // In order not to deadlock here (or rather throw an error),
        // these actions should be performed asynchronously.
        // However, some browsers (i.e. Safari) require user interaction
        // in order to open the virtual keyboard.
        // That is why we are checking whether Ruffle already has focus:
        //  1. if it does, no focus events will be dispatched to
        //     the player when we focus the virtual keyboard, and
        //  2. if it doesn't, the action shouldn't be a result of user
        //     interaction and focusing synchronously wouldn't work anyway.
        if (this.instance?.has_focus()) {
            this.virtualKeyboard.focus({ preventScroll: true });
        } else {
            setTimeout(() => {
                this.virtualKeyboard.focus({ preventScroll: true });
            }, 0);
        }
    }

    protected closeVirtualKeyboard(): void {
        // Note that closing the keyboard is a little tricky, as we cannot
        // just remove the focus here, as the player should still be focused.
        // We want to switch the focus to the container instead, but the user may also
        // click away from the player, and in that case we do not want to re-focus it.
        // We also have to take into account that the keyboard may be
        // closed even if the player doesn't have focus at all.
        // That's why we have to "transfer" the focus from the keyboard to the container.
        if (this.isVirtualKeyboardFocused()) {
            this.container.focus({ preventScroll: true });
        }
    }

    protected isVirtualKeyboardFocused(): boolean {
        return this.shadow.activeElement === this.virtualKeyboard;
    }

    private contextMenuItems(): Array<ContextMenuItem | null> {
        const items: Array<ContextMenuItem | null> = [];
        const addSeparator = () => {
            // Don't start with or duplicate separators.
            if (items.length > 0 && items[items.length - 1] !== null) {
                items.push(null);
            }
        };

        if (this.instance && this.isPlaying) {
            const customItems: {
                readonly caption: string;
                readonly checked: boolean;
                readonly enabled: boolean;
                readonly separatorBefore: boolean;
            }[] = this.instance.prepare_context_menu();
            customItems.forEach((item, index) => {
                if (item.separatorBefore) {
                    addSeparator();
                }
                items.push({
                    text: item.caption,
                    onClick: async () =>
                        this.instance?.run_context_menu_callback(index),
                    enabled: item.enabled,
                    checked: item.checked,
                });
            });

            addSeparator();
        }

        if (this.fullscreenEnabled) {
            if (this.isFullscreen) {
                items.push({
                    text: text("context-menu-exit-fullscreen"),
                    onClick: async () => this.setFullscreen(false),
                });
            } else {
                items.push({
                    text: text("context-menu-enter-fullscreen"),
                    onClick: async () => this.setFullscreen(true),
                });
            }
        }

        items.push({
            text: text("context-menu-volume-controls"),
            onClick: async () => {
                this.openVolumeControls();
            },
        });

        if (
            this.instance &&
            this.swfUrl &&
            this.loadedConfig &&
            this.loadedConfig.showSwfDownload === true
        ) {
            addSeparator();
            items.push({
                text: text("context-menu-download-swf"),
                onClick: this.downloadSwf.bind(this),
            });
        }

        if (navigator.clipboard && window.isSecureContext) {
            items.push({
                text: text("context-menu-copy-debug-info"),
                onClick: () =>
                    navigator.clipboard.writeText(this.getPanicData()),
            });
        }

        if (this.checkSaves()) {
            items.push({
                text: text("context-menu-open-save-manager"),
                onClick: this.openSaveManager.bind(this),
            });
        }

        addSeparator();

        items.push({
            text: text("context-menu-about-ruffle", {
                flavor: isExtension ? "extension" : "",
                version: buildInfo.versionName,
            }),
            async onClick() {
                window.open(RUFFLE_ORIGIN, "_blank");
            },
        });
        // Give option to disable context menu when touch support is being used
        // to avoid a long press triggering the context menu. (#1972)
        if (this.isTouch) {
            addSeparator();
            items.push({
                text: text("context-menu-hide"),
                onClick: async () => {
                    this.contextMenuForceDisabled = true;
                },
            });
        }
        return items;
    }

    private pointerDown(event: PointerEvent) {
        this.pointerDownPosition = new Point(event.pageX, event.pageY);
        this.pointerMoveMaxDistance = 0;
        this.startLongPressTimer();
    }

    private clearLongPressTimer(): void {
        if (this.longPressTimer) {
            clearTimeout(this.longPressTimer);
            this.longPressTimer = null;
        }
    }

    private startLongPressTimer(): void {
        const longPressTimeout = 800;
        this.clearLongPressTimer();
        this.longPressTimer = setTimeout(
            () => this.clearLongPressTimer(),
            longPressTimeout,
        );
    }

    private checkLongPressMovement(event: PointerEvent): void {
        if (this.pointerDownPosition !== null) {
            const currentPosition = new Point(event.pageX, event.pageY);
            const distance =
                this.pointerDownPosition.distanceTo(currentPosition);
            if (distance > this.pointerMoveMaxDistance) {
                this.pointerMoveMaxDistance = distance;
            }
        }
    }

    private checkLongPress(event: PointerEvent): void {
        const maxAllowedDistance = 15;
        if (this.longPressTimer) {
            this.clearLongPressTimer();
            // The pointerType condition is to ensure right-click does not trigger
            // a context menu the wrong way the first time you right-click,
            // before contextMenuSupported is set.
        } else if (
            !this.contextMenuSupported &&
            event.pointerType !== "mouse" &&
            this.pointerMoveMaxDistance < maxAllowedDistance
        ) {
            // TODO Implement handling right clicks for mobile.
            this.showContextMenu(event);
        }
    }

    protected suppressContextMenu(): void {
        this._suppressContextMenu = true;
    }

    private showContextMenu(event: MouseEvent | PointerEvent): void {
        if (this.panicked) {
            return;
        }

        // If Shift is held while right-clicking, hide our custom menu and show
        // the browser's native context menu instead.
        // Shift+right-click works consistently on Windows, macOS, and Linux.
        if (event.type === "contextmenu" && event.shiftKey) {
            this.hideContextMenu();
            return;
        }

        event.preventDefault();

        if (this._suppressContextMenu) {
            this._suppressContextMenu = false;
            return;
        }

        if (this.shadow.querySelectorAll(".modal:not(.hidden)").length !== 0) {
            return;
        }

        // TODO Currently when opening context menu,
        //   mouse up event is fired on mouse up,
        //   but should be on context menu close.
        if (event.type === "contextmenu") {
            this.contextMenuSupported = true;
            document.documentElement.addEventListener(
                "click",
                this.hideContextMenu.bind(this),
                {
                    once: true,
                },
            );
        } else {
            document.documentElement.addEventListener(
                "pointerup",
                this.hideContextMenu.bind(this),
                { once: true },
            );
            event.stopPropagation();
        }

        if (
            [false, ContextMenu.Off].includes(
                this.loadedConfig?.contextMenu ?? ContextMenu.On,
            ) ||
            (this.isTouch &&
                this.loadedConfig?.contextMenu ===
                    ContextMenu.RightClickOnly) ||
            this.contextMenuForceDisabled
        ) {
            return;
        }

        // Clear all context menu items.
        while (this.contextMenuElement.firstChild) {
            this.contextMenuElement.removeChild(
                this.contextMenuElement.firstChild,
            );
        }

        const items = this.contextMenuItems();
        const hasCheckmarks = items.some(
            (item) => item !== null && item.checked !== undefined,
        );
        this.contextMenuElement.classList.toggle(
            "has-checkmarks",
            hasCheckmarks,
        );

        // Populate context menu items.
        for (const item of items) {
            if (item === null) {
                this.contextMenuElement.appendChild(
                    <li class="menu-separator">
                        <hr />
                    </li>,
                );
            } else {
                const { text, onClick, enabled, checked } = item;

                const menuItem = (
                    <li
                        class={{
                            "menu-item": true,
                            disabled: enabled === false,
                            checked: checked === true,
                        }}
                        data-text={text}
                    >
                        {text}
                    </li>
                ) as HTMLElement;
                this.contextMenuElement.appendChild(menuItem);

                if (enabled !== false) {
                    const itemAction = async (event: MouseEvent) => {
                        // Prevent right-clicks from displaying the browser context menu.
                        event.preventDefault();

                        // Prevent the menu from being destroyed.
                        // It's required when we're dealing with async callbacks,
                        // as the async callback may still use the menu in the future.
                        event.stopPropagation();

                        await onClick(event);

                        // Then we have to close the context menu manually after the callback finishes.
                        this.hideContextMenu();
                    };
                    if (this.contextMenuSupported) {
                        menuItem.addEventListener("click", itemAction);
                        menuItem.addEventListener("contextmenu", itemAction);
                    } else {
                        menuItem.addEventListener("pointerup", itemAction);
                    }
                }
            }
        }

        this.contextMenuOverlay.classList.remove("hidden");

        const playerRect = this.element.getBoundingClientRect();
        const contextMenuRect = this.contextMenuElement.getBoundingClientRect();

        // We need to get the viewport element in order to properly detect the
        // viewport size. We cannot use window.innerWidth, because it doesn't
        // take into account the scrollbar. Unfortunately, the viewport element
        // is different in standards mode (documentElement) compared to quirks
        // mode (body).
        //
        // In standards mode, scrollingElement always returns the
        // documentElement, in quirks mode it sometimes returns body, sometimes
        // null. As we don't care about scrollability, we can just assume quirks
        // mode and get the body when it's null.
        const viewportElement = document.scrollingElement || document.body;

        const menuWidth = contextMenuRect.width;
        const menuHeight = contextMenuRect.height;
        const vw = viewportElement.clientWidth;
        const vh = viewportElement.clientHeight;

        // Flip the menu above/left of the cursor (like native context menus)
        // when it would overflow, falling back to clamping if there's no room.
        let cx = event.clientX;
        if (cx + menuWidth > vw) {
            cx =
                event.clientX - menuWidth >= 0
                    ? event.clientX - menuWidth
                    : vw - menuWidth;
        }

        let cy = event.clientY;
        if (cy + menuHeight > vh) {
            cy =
                event.clientY - menuHeight >= 0
                    ? event.clientY - menuHeight
                    : vh - menuHeight;
        }

        const x = cx - playerRect.x;
        const y = cy - playerRect.y;

        const isRtl =
            getComputedStyle(this.contextMenuElement).direction === "rtl";

        this.contextMenuElement.style.top = `${y}px`;
        if (isRtl) {
            this.contextMenuElement.style.right = `${playerRect.width - x}px`;
            this.contextMenuElement.style.left = "";
        } else {
            this.contextMenuElement.style.right = "";
            this.contextMenuElement.style.left = `${x}px`;
        }
    }

    private hideContextMenu(): void {
        this.instance?.clear_custom_menu_items();
        this.contextMenuOverlay.classList.add("hidden");
    }

    /**
     * Pauses this player.
     *
     * No more frames, scripts or sounds will be executed.
     * This movie will be considered inactive and will not wake up until resumed.
     */
    pause(): void {
        if (this.instance) {
            this.instance.pause();
            this.playButton.style.display = "block";
        }
    }

    private audioState(): string {
        if (this.instance) {
            const audioContext = this.instance.audio_context();
            return (audioContext && audioContext.state) || "running";
        }
        return "suspended";
    }

    private unmuteOverlayClicked(): void {
        if (this.instance) {
            if (this.audioState() !== "running") {
                const audioContext = this.instance.audio_context();
                if (audioContext) {
                    audioContext.resume();
                }
            }
            this.unmuteOverlay.style.display = "none";
        }
    }

    /**
     * Plays a silent sound based on the AudioContext's sample rate.
     *
     * This is used to unmute audio on iOS and iPadOS when silent mode is enabled on the device (issue 1552).
     */
    private unmuteAudioContext(): void {
        // No need to play the dummy sound again once audio is unmuted.
        if (isAudioContextUnmuted) {
            return;
        }

        // TODO: Use `navigator.userAgentData` to detect the platform when support improves?
        // Edit (danielhjacobs): Probably not an option since it's only available in secure contexts
        if (navigator.maxTouchPoints < 1) {
            isAudioContextUnmuted = true;
            return;
        }
        if ("audioSession" in navigator) {
            // On browsers which support it (Safari 16.4+), we can specify https://www.w3.org/TR/audio-session/#audio-session-types
            (navigator.audioSession as AudioSession).type = "playback";
        } else {
            // This is a workaround for iOS versions without audioSession support
            this.container.addEventListener(
                "click",
                () => {
                    if (isAudioContextUnmuted) {
                        return;
                    }

                    const audioContext = this.instance?.audio_context();
                    if (!audioContext) {
                        return;
                    }

                    const audio = new Audio();
                    audio.src = (() => {
                        // Returns a seven samples long 8 bit mono WAVE file.
                        // This is required to prevent the AudioContext from desyncing and crashing.
                        const arrayBuffer = new ArrayBuffer(10);
                        const dataView = new DataView(arrayBuffer);
                        const sampleRate = audioContext.sampleRate;
                        dataView.setUint32(0, sampleRate, true);
                        dataView.setUint32(4, sampleRate, true);
                        dataView.setUint16(8, 1, true);
                        const missingCharacters = window
                            .btoa(
                                String.fromCharCode(
                                    ...new Uint8Array(arrayBuffer),
                                ),
                            )
                            .slice(0, 13);
                        return `data:audio/wav;base64,UklGRisAAABXQVZFZm10IBAAAAABAAEA${missingCharacters}AgAZGF0YQcAAACAgICAgICAAAA=`;
                    })();

                    audio.load();
                    audio
                        .play()
                        .then(() => {
                            isAudioContextUnmuted = true;
                        })
                        .catch((err) => {
                            console.warn(`Failed to play dummy sound: ${err}`);
                        });
                },
                { once: true },
            );
        }
    }

    /**
     * Converts a dimension attribute on an HTML embed/object element to a valid CSS dimension.
     * HTML element dimensions are unitless, but can also be percentages.
     * Add a 'px' unit unless the value is a percentage.
     * Returns null if this is not a valid dimension.
     *
     * @param attribute The attribute to convert
     *
     * @private
     */
    private static htmlDimensionToCssDimension(
        attribute: string,
    ): string | null {
        if (attribute) {
            const match = attribute.match(DIMENSION_REGEX);
            if (match) {
                let out = match[1]!;
                if (!match[3]) {
                    // Unitless -- add px for CSS.
                    out += "px";
                }
                return out;
            }
        }
        return null;
    }

    public callExternalInterface(name: string, args: unknown[]) {
        return this.instance?.call_exposed_callback(name, args);
    }

    protected getObjectId(): string | null {
        return this.element.getAttribute("name");
    }

    /**
     * Sets a trace observer on this flash player.
     *
     * The observer will be called, as a function, for each message that the playing movie will "trace" (output).
     *
     * @param observer The observer that will be called for each trace.
     */
    set traceObserver(observer: ((message: string) => void) | null) {
        this.instance?.set_trace_observer(observer);
    }

    /**
     * Get data included in any panic of this ruffle-player
     *
     * @returns A string containing all the data included in the panic.
     */
    private getPanicData(): string {
        let result = "\n# Player Info\n";
        result += `Allows script access: ${
            this.loadedConfig ? this.loadedConfig.allowScriptAccess : false
        }\n`;
        result += `${this.rendererDebugInfo}\n`;
        result += this.debugPlayerInfo();

        result += "\n# Page Info\n";
        result += `Page URL: ${document.location.href}\n`;
        if (this.swfUrl) {
            result += `SWF URL: ${this.swfUrl}\n`;
        }

        result += "\n# Browser Info\n";
        result += `User Agent: ${window.navigator.userAgent}\n`;
        result += `Platform: ${window.navigator.platform}\n`;
        result += `Has touch support: ${window.navigator.maxTouchPoints > 0}\n`;

        result += "\n# Ruffle Info\n";
        result += `Version: ${buildInfo.versionNumber}\n`;
        result += `Name: ${buildInfo.versionName}\n`;
        result += `Channel: ${buildInfo.versionChannel}\n`;
        result += `Built: ${buildInfo.buildDate}\n`;
        result += `Commit: ${buildInfo.commitHash}\n`;
        result += `Is extension: ${isExtension}\n`;

        result += "\n# Metadata\n";
        if (this.metadata) {
            for (const [key, value] of Object.entries(this.metadata)) {
                result += `${key}: ${value}\n`;
            }
        }

        return result;
    }

    /**
     * Panics this specific player, forcefully destroying all resources and displays an error message to the user.
     *
     * This should be called when something went absolutely, incredibly and disastrously wrong and there is no chance
     * of recovery.
     *
     * Ruffle will attempt to isolate all damage to this specific player instance, but no guarantees can be made if there
     * was a core issue which triggered the panic. If Ruffle is unable to isolate the cause to a specific player, then
     * all players will panic and Ruffle will become "poisoned" - no more players will run on this page until it is
     * reloaded fresh.
     *
     * @param error The error, if any, that triggered this panic.
     */
    protected panic(error: Error | null): void {
        if (this.panicked) {
            // Only show the first major error, not any repeats - they aren't as important
            return;
        }
        this.panicked = true;
        this.hideSplashScreen();
        const originalError = error;

        if (
            error instanceof Error &&
            (error.name === "AbortError" ||
                error.message.includes("AbortError"))
        ) {
            // Firefox: Don't display the panic screen if the user leaves the page while something is still loading
            return;
        } else if (error instanceof LoadRuffleWasmError) {
            const openInNewTab = this.loadedConfig?.openInNewTab;
            const swfUrl =
                this.loadedConfig && "url" in this.loadedConfig
                    ? new URL(this.loadedConfig.url, document.baseURI)
                    : undefined;
            if (openInNewTab && swfUrl) {
                // If it is possible to open the SWF in a new tab offer that option if the WASM failed to load
                this.addOpenInNewTabMessage(openInNewTab, swfUrl);
                return;
            }
            error = error.cause;
        }

        const errorArray: Array<string | null> & {
            stackIndex: number;
            avmStackIndex: number;
        } = Object.assign([], {
            stackIndex: -1,
            avmStackIndex: -1,
        });

        errorArray.push("# Error Info\n");

        if (error instanceof Error) {
            errorArray.push(`Error name: ${error.name}\n`);
            errorArray.push(`Error message: ${error.message}\n`);
            if (error.stack) {
                const stackIndex =
                    errorArray.push(
                        `Error stack:\n\`\`\`\n${error.stack}\n\`\`\`\n`,
                    ) - 1;
                if (error.avmStack) {
                    errorArray.avmStackIndex =
                        errorArray.push(
                            `AVM2 stack:\n\`\`\`\n    ${error.avmStack
                                .trim()
                                .replace(/\t/g, "    ")}\n\`\`\`\n`,
                        ) - 1;
                }
                errorArray.stackIndex = stackIndex;
            }
        } else {
            errorArray.push(`Error: ${error}\n`);
        }

        errorArray.push(this.getPanicData());

        // Clears out any existing content (ie play button or canvas) and replaces it with the error screen
        showPanicScreen(this.container, originalError, errorArray, this.swfUrl);

        // Do this last, just in case it causes any cascading issues.
        this.destroy();
    }

    private addOpenInNewTabMessage(
        openInNewTab: (swf: URL) => void,
        swfUrl: URL,
    ) {
        const url = new URL(swfUrl);
        if (this.loadedConfig?.parameters) {
            const parameters = sanitizeParameters(
                this.loadedConfig?.parameters,
            );
            Object.entries(parameters).forEach(([key, value]) => {
                url.searchParams.set(key, value);
            });
        }
        this.hideSplashScreen();

        const newTabMessage = (
            <div>
                {textAsParagraphs("message-cant-embed")}
                <div>
                    <a href="#" onClick={() => openInNewTab(url)}>
                        {text("open-in-new-tab")}
                    </a>
                </div>
            </div>
        ) as HTMLDivElement;
        this.displayMessageOrElement(newTabMessage, true);
    }

    protected displayRootMovieDownloadFailedMessage(
        invalidSwf: boolean,
        fetchError: string,
    ): void {
        const openInNewTab = this.loadedConfig?.openInNewTab;
        if (
            openInNewTab &&
            this.swfUrl &&
            window.location.origin !== this.swfUrl.origin
        ) {
            this.addOpenInNewTabMessage(openInNewTab, this.swfUrl);
        } else {
            const fetchStatusNotOk = fetchError.includes(
                "HTTP Status is not OK:",
            );
            const error = invalidSwf
                ? new InvalidSwfError(this.swfUrl)
                : new LoadSwfError(this.swfUrl, fetchStatusNotOk);
            this.panic(error);
        }
    }

    /**
     * Show a dismissible message in front of the player.
     *
     * @param message The message shown to the user, which can be a string or element.
     * @param omitContinueButton If true, the continue button will not be shown.
     */
    private displayMessageOrElement(
        message: string | HTMLDivElement,
        omitContinueButton?: boolean,
    ): void {
        const messageContent =
            message instanceof HTMLDivElement ? message : <p>{message}</p>;

        const continueButton = !omitContinueButton ? (
            <div>
                <button id="continue-btn">{text("continue")}</button>
            </div>
        ) : null;

        const messageOverlay = (
            <div id="message-overlay">
                <div class="message">
                    {messageContent}
                    {continueButton}
                </div>
            </div>
        );

        this.container.prepend(messageOverlay);

        if (!omitContinueButton) {
            const continueBtn = this.container.querySelector(
                "#continue-btn",
            ) as HTMLButtonElement;
            continueBtn.onclick = () => {
                messageOverlay.parentNode!.removeChild(messageOverlay);
            };
        }
    }

    /**
     * Show a dismissible message in front of the player.
     *
     * @param message The message shown to the user.
     */
    public displayMessage(message: string): void {
        this.displayMessageOrElement(message);
    }

    /**
     * Inform the user that the browser restored the file from the back/forward cache.
     */
    protected displayRestoredFromBfcacheMessage(): void {
        // Do not display the message if another one is already shown or website opted out.
        if (
            this.container.querySelector("#message-overlay") !== null ||
            this.loadedConfig?.bfcacheBehavior === BfcacheBehavior.Restore
        ) {
            return;
        }
        if (this.loadedConfig?.bfcacheBehavior === BfcacheBehavior.Reload) {
            this.reload();
            return;
        }
        const message = textAsParagraphs("message-restored-from-bfcache");
        this.displayMessageOrElement(message);

        // Remove the message element if it doesn't fit in the container, to avoid potential blocking situations.
        const messageOverlay = this.container.querySelector(
            "#message-overlay",
        )! as HTMLElement;
        if (
            messageOverlay.scrollWidth > messageOverlay.offsetWidth ||
            messageOverlay.scrollHeight > messageOverlay.offsetHeight
        ) {
            messageOverlay.parentNode!.removeChild(messageOverlay);
        }
    }

    /**
     * Show a video that uses an unsupported codec in a pop up.
     *
     * @param url The url of the video to be shown over the canvas.
     */
    protected displayUnsupportedVideo(url: string): void {
        const videoHolder = this.videoModal.querySelector("#video-holder");
        if (videoHolder) {
            const video = (
                <video
                    src={url}
                    autoplay={true}
                    controls={true}
                    onContextMenu={(event) => event.stopPropagation()}
                />
            );
            videoHolder.textContent = "";
            videoHolder.appendChild(video);
            this.videoModal.classList.remove("hidden");
        }
    }

    protected displayClipboardModal(accessDenied: boolean): void {
        const description = this.clipboardModal.querySelector(
            "#clipboard-modal-description",
        );
        if (description) {
            description.textContent = text("clipboard-message-description", {
                variant: accessDenied ? "access-denied" : "unsupported",
            });
            this.clipboardModal.classList.remove("hidden");
        }
    }

    private hideSplashScreen(): void {
        this.splashScreen.classList.add("hidden");
        this.container.classList.remove("hidden");
    }

    private showSplashScreen(): void {
        this.splashScreen.classList.remove("hidden");
        this.container.classList.add("hidden");
    }

    protected setMetadata(metadata: MovieMetadata) {
        this.metadata = metadata;
        // TODO: Switch this to ReadyState.Loading when we have streaming support.
        this._readyState = ReadyState.Loaded;
        this.hideSplashScreen();
        this.element.dispatchEvent(
            new CustomEvent(InnerPlayer.LOADED_METADATA),
        );
        // TODO: Move this to whatever function changes the ReadyState to Loaded when we have streaming support.
        this.element.dispatchEvent(new CustomEvent(InnerPlayer.LOADED_DATA));
    }
}

/**
 * The volume controls of the Ruffle web GUI.
 */
class VolumeControls {
    isMuted: boolean;
    volume: number;

    constructor(isMuted: boolean, volume: number) {
        this.isMuted = isMuted;
        this.volume = volume;
    }

    /**
     * Returns the volume between 0 and 1 (calculated out of the
     * checkbox and the slider).
     *
     * @returns The volume between 0 and 1.
     */
    public get_volume(): number {
        return !this.isMuted ? this.volume / 100 : 0;
    }
}

/**
 * Returns the URLLoadOptions that have been provided for a specific movie.
 *
 * The function getOptionString is given as an argument and used to get values of configuration
 * options that have been overwritten for this specific movie.
 *
 * The returned URLLoadOptions interface only contains values for the configuration options
 * that have been overwritten for the movie and no default values.
 * This is necessary because any default values would overwrite other configuration
 * settings with a lower priority (e.g. the general RufflePlayer config).
 *
 * @param url The url of the movie.
 * @param getOptionString A function that takes the name of a configuration option.
 * If that configuration option has been overwritten for this specific movie, it returns that value.
 * Otherwise, it returns null.
 * @returns The URLLoadOptions for the movie.
 */
export function getPolyfillOptions(
    url: string,
    getOptionString: (optionName: string) => string | null,
): URLLoadOptions {
    const options: URLLoadOptions = { url };

    const allowNetworking = getOptionString("allowNetworking");
    if (allowNetworking !== null) {
        options.allowNetworking = allowNetworking as NetworkingAccessMode;
    }
    const allowScriptAccess = parseAllowScriptAccess(
        getOptionString("allowScriptAccess"),
        url,
    );
    if (allowScriptAccess !== null) {
        options.allowScriptAccess = allowScriptAccess;
    }
    const backgroundColor = getOptionString("bgcolor");
    if (backgroundColor !== null) {
        options.backgroundColor = backgroundColor;
    }
    const base = getOptionString("base");
    if (base !== null) {
        // "." tells Flash Player to load relative URLs from the SWF's directory
        // All other base values are evaluated relative to the page URL
        if (base === ".") {
            const swfUrl = new URL(url, document.baseURI);
            options.base = new URL(base, swfUrl).href;
        } else {
            options.base = base;
        }
    }
    const menu = parseBoolean(getOptionString("menu"));
    if (menu !== null) {
        options.menu = menu;
    }
    const allowFullscreen = parseBoolean(getOptionString("allowFullScreen"));
    if (allowFullscreen !== null) {
        options.allowFullscreen = allowFullscreen;
    }
    const parameters = getOptionString("flashvars");
    if (parameters !== null) {
        options.parameters = parameters;
    }
    const quality = getOptionString("quality");
    if (quality !== null) {
        options.quality = quality;
    }
    const salign = getOptionString("salign");
    if (salign !== null) {
        options.salign = salign;
    }
    const scale = getOptionString("scale");
    if (scale !== null) {
        options.scale = scale;
    }
    const wmode = getOptionString("wmode");
    if (wmode !== null) {
        options.wmode = wmode as WindowMode;
    }
    const fullScreenAspectRatio = getOptionString("fullScreenAspectRatio");
    if (fullScreenAspectRatio !== null) {
        options.fullScreenAspectRatio = fullScreenAspectRatio;
    }

    return options;
}

/**
 * Returns whether the given filename is a Youtube Flash source.
 *
 * @param filename The filename to test.
 * @returns True if the filename is a Youtube Flash source.
 */
export function isYoutubeFlashSource(filename: string | null): boolean {
    if (filename) {
        let pathname = "";
        let hostname = "";
        try {
            // A base URL is required if `filename` is a relative URL, but we don't need to detect the real URL origin.
            const url = new URL(filename, RUFFLE_ORIGIN);
            pathname = url.pathname;
            hostname = url.hostname;
        } catch (_err) {
            // Some invalid filenames, like `///`, could raise a TypeError. Let's fail silently in this situation.
        }
        // See https://wiki.mozilla.org/QA/Youtube_Embedded_Rewrite
        if (
            pathname.startsWith("/v/") &&
            /^(?:www\.|m\.)?youtube(?:-nocookie)?\.com|youtu\.be$/i.test(
                hostname,
            )
        ) {
            return true;
        }
    }
    return false;
}

/**
 * Workaround Youtube mixed content if upgradeToHttps is true.
 *
 * @param elem The element to change.
 * @param attr The attribute to adjust.
 */
export function workaroundYoutubeMixedContent(
    elem: Element,
    attr: string,
): void {
    const value = elem.getAttribute(attr);
    const config = window.RufflePlayer?.config ?? {};
    if (value) {
        try {
            const url = new URL(value);
            if (
                url.protocol === "http:" &&
                window.location.protocol === "https:" &&
                (!("upgradeToHttps" in config) ||
                    config.upgradeToHttps !== false)
            ) {
                url.protocol = "https:";
                elem.setAttribute(attr, url.toString());
            }
        } catch (_err) {
            // Some invalid filenames, like `///`, could raise a TypeError. Let's fail silently in this situation.
        }
    }
}

/**
 * Determine if an element is a child of a node that was not supported
 * in non-HTML5 compliant browsers. If so, the element was meant to be
 * used as a fallback content.
 *
 * @param elem The element to test.
 * @returns True if the element is inside an <audio> or <video> node.
 */
export function isFallbackElement(elem: Element): boolean {
    let parent = elem.parentElement;
    while (parent !== null) {
        switch (parent.tagName) {
            case "AUDIO":
            case "VIDEO":
                return true;
        }
        parent = parent.parentElement;
    }
    return false;
}

/**
 * Prompt the user to download a file.
 *
 * @param blob The content to download.
 * @param name The name to give the file.
 */
function saveFile(blob: Blob, name: string): void {
    const blobURL = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = blobURL;
    link.download = name;
    link.click();
    URL.revokeObjectURL(blobURL);
}

/**
 * Create a new Uint8Array object from a base64-encoded string.
 *
 * @param bytesBase64 The base64-encoded string.
 * @returns The new Uint8Array.
 */
function base64ToArray(bytesBase64: string): Uint8Array<ArrayBuffer> {
    const byteString = atob(bytesBase64);
    return Uint8Array.from(byteString, (char) => char.charCodeAt(0));
}

/**
 * Create a new Blob of the given type from a base64-encoded string.
 *
 * @param bytesBase64 The base64-encoded string.
 * @param mimeString The MIME type for the encoded string.
 * @returns The new Blob.
 */
function base64ToBlob(bytesBase64: string, mimeString: string): Blob {
    const ab = base64ToArray(bytesBase64);
    return new Blob([ab], { type: mimeString });
}

/**
 * Check if string is a base-64 encoded SOL file.
 *
 * @param solData The base-64 encoded SOL string.
 * @returns If the string represent a base-64 encoded SOL file.
 */
function isB64SOL(solData: string): boolean {
    try {
        const decodedData = atob(solData);
        return isSolData(decodedData);
    } catch (_e) {
        return false;
    }
}

/**
 * Check if string is structured like SOL data up until the end of the header.
 * See https://www.sans.org/blog/local-shared-objects-aka-flash-cookies/.
 *
 * @param data The SOL string.
 * @returns If the string seemingly represents an SOL file.
 */
function isSolData(data: string): boolean {
    return (
        // First two bytes are a magic value (0x00 0xbf)
        data.charCodeAt(0) === 0x00 &&
        data.charCodeAt(1) === 0xbf &&
        // Seventh through tenth bytes are another magic value (ASCII value of TCSO)
        data.slice(6, 10) === "TCSO" &&
        // Next six bytes are padding (0x00 0x04 0x00 0x00 0x00 0x00)
        [0x00, 0x04, 0x00, 0x00, 0x00, 0x00].every(
            (v, i) => data.charCodeAt(10 + i) === v,
        )
    );
}

/**
 * Parses a given string or null value to a boolean or null and returns it.
 *
 * @param value The string or null value that should be parsed to a boolean or null.
 * @returns The string as a boolean, if it exists and contains a boolean, otherwise null.
 */
function parseBoolean(value: string | null): boolean | null {
    switch (value?.toLowerCase()) {
        case "true":
            return true;
        case "false":
            return false;
        default:
            return null;
    }
}

/**
 * Parses a string with script access options or null and returns whether the script
 * access options allow the SWF file with the given URL to call JavaScript code in
 * the surrounding HTML file if they exist correctly, otherwise null.
 *
 * @param access The string with the script access options or null.
 * @param url The URL of the SWF file.
 * @returns Whether the script access options allow the SWF file with the given URL to
 * call JavaScript code in the surrounding HTML file if they exist correctly, otherwise null.
 */
function parseAllowScriptAccess(
    access: string | null,
    url: string,
): boolean | null {
    switch (access?.toLowerCase()) {
        case "always":
            return true;
        case "never":
            return false;
        case "samedomain":
            try {
                return (
                    new URL(window.location.href).origin ===
                    new URL(url, window.location.href).origin
                );
            } catch {
                return false;
            }
        default:
            return null;
    }
}

/**
 * Detect direction (LTR/RTL) of the preferred language of the browser.
 *
 * @returns 'ltr' or 'rtl' depending on the detected direction
 */
function detectBrowserDirection(): string {
    let browserLocale;
    try {
        browserLocale = new Intl.Locale(navigator.language);
    } catch {
        // The language can be invalid, e.g. empty, depending on browser settings.
        return "ltr";
    }

    let textInfo;
    if (
        "getTextInfo" in browserLocale &&
        typeof browserLocale.getTextInfo === "function"
    ) {
        textInfo = browserLocale.getTextInfo();
    } else if (
        "textInfo" in browserLocale &&
        typeof browserLocale.textInfo === "object"
    ) {
        textInfo = browserLocale.textInfo;
    } else {
        return "ltr";
    }

    if (
        typeof textInfo === "object" &&
        "direction" in textInfo &&
        typeof textInfo.direction === "string"
    ) {
        return textInfo.direction || "ltr";
    }

    return "ltr";
}

type DocumentNamedAccessGetter = () =>
    HTMLElement | HTMLCollectionOf<HTMLElement> | undefined;

const documentNamedAccessElements = new Map<string, Set<HTMLElement>>();
const documentNamedAccessNames = new WeakMap<HTMLElement, Set<string>>();
const documentNamedAccessGetters = new Map<string, DocumentNamedAccessGetter>();
const documentNamedAccessBlockedNames = new Set<string>();
const documentNamedAccessDeferredNativeDescriptors = new Map<
    string,
    PropertyDescriptor
>();

let documentNamedAccessMutationObserver: MutationObserver | null = null;

interface NativeDocumentNamedAccessBehavior {
    documentSetReturnsTrue: boolean;
    collectionNamedSetReturnsTrue: boolean;
    collectionNamedDefineReturnsTrue: boolean;
    collectionIndexedSetReturnsTrue: boolean;
    collectionIndexedDefineReturnsTrue: boolean;
    collectionUnsupportedIndexedSetReturnsTrue: boolean;
    collectionUnsupportedIndexedDefineReturnsTrue: boolean;
    overridesOwnProperties: boolean;
    canOverrideNativeProperty: boolean;
}

let nativeDocumentNamedAccessBehavior:
    NativeDocumentNamedAccessBehavior | undefined;

/**
 * Measure the current browser's native Document and HTMLCollection named
 * property behavior. Flash embeds and objects use these browser-defined
 * platform objects; the Flash plugin does not implement named access itself.
 *
 * @returns The native property operation results for this browser.
 */
function getNativeDocumentNamedAccessBehavior(): NativeDocumentNamedAccessBehavior {
    if (nativeDocumentNamedAccessBehavior) {
        return nativeDocumentNamedAccessBehavior;
    }

    const behavior: NativeDocumentNamedAccessBehavior = {
        documentSetReturnsTrue: false,
        collectionNamedSetReturnsTrue: false,
        collectionNamedDefineReturnsTrue: false,
        collectionIndexedSetReturnsTrue: false,
        collectionIndexedDefineReturnsTrue: false,
        collectionUnsupportedIndexedSetReturnsTrue: false,
        collectionUnsupportedIndexedDefineReturnsTrue: false,
        overridesOwnProperties: false,
        canOverrideNativeProperty: false,
    };
    const root = document.documentElement;
    if (!root) {
        nativeDocumentNamedAccessBehavior = behavior;
        return behavior;
    }

    const namedDocument = document as unknown as Record<string, unknown>;
    const probeElements: HTMLElement[] = [];
    let nameIndex = 0;
    const nextName = (kind: string): string => {
        let name = "__ruffle_named_access_probe_" + kind + "_" + nameIndex++;
        while (Reflect.has(document, name)) {
            name = "__ruffle_named_access_probe_" + kind + "_" + nameIndex++;
        }
        return name;
    };
    const createEmbed = (name: string, id: string): HTMLEmbedElement => {
        const element = document.createElement("embed") as HTMLEmbedElement;
        element.name = name;
        element.id = id;
        element.style.display = "none";
        return element;
    };
    const append = (...elements: HTMLEmbedElement[]): void => {
        for (const element of elements) {
            probeElements.push(element);
            root.appendChild(element);
        }
    };
    const remove = (...elements: HTMLEmbedElement[]): void => {
        for (const element of elements) {
            element.remove();
            const index = probeElements.indexOf(element);
            if (index !== -1) {
                probeElements.splice(index, 1);
            }
        }
    };

    try {
        const expandoName = nextName("expando");
        const expandoValue = {};
        Object.defineProperty(document, expandoName, {
            value: expandoValue,
            writable: true,
            enumerable: true,
            configurable: true,
        });
        const expandoEmbed = createEmbed(expandoName, expandoName + "_id");
        append(expandoEmbed);
        behavior.overridesOwnProperties =
            namedDocument[expandoName] === expandoEmbed;
        remove(expandoEmbed);
        Reflect.deleteProperty(document, expandoName);

        const documentName = nextName("document");
        const documentEmbed = createEmbed(documentName, documentName + "_id");
        append(documentEmbed);
        behavior.documentSetReturnsTrue = Reflect.set(
            document,
            documentName,
            "ignored document assignment",
        );
        remove(documentEmbed);
        Reflect.deleteProperty(document, documentName);

        const collectionName = nextName("collection");
        const first = createEmbed(collectionName, collectionName + "_first");
        const second = createEmbed(collectionName, collectionName + "_second");
        append(first, second);
        const collection = namedDocument[collectionName];
        if (collection instanceof HTMLCollection) {
            behavior.collectionNamedSetReturnsTrue = Reflect.set(
                collection,
                first.id,
                "ignored named assignment",
            );
            behavior.collectionNamedDefineReturnsTrue = Reflect.defineProperty(
                collection,
                second.id,
                { value: "ignored named definition" },
            );
            behavior.collectionIndexedSetReturnsTrue = Reflect.set(
                collection,
                "0",
                "ignored indexed assignment",
            );
            behavior.collectionIndexedDefineReturnsTrue =
                Reflect.defineProperty(collection, "1", {
                    value: "ignored indexed definition",
                });
            behavior.collectionUnsupportedIndexedSetReturnsTrue = Reflect.set(
                collection,
                "12",
                "ignored unsupported indexed assignment",
            );
            behavior.collectionUnsupportedIndexedDefineReturnsTrue =
                Reflect.defineProperty(collection, "13", {
                    value: "ignored unsupported indexed definition",
                    configurable: true,
                });
        }
        remove(first, second);
        Reflect.deleteProperty(document, collectionName);

        const overrideName = nextName("override");
        const overrideFirst = createEmbed(
            overrideName,
            overrideName + "_first",
        );
        const overrideSecond = createEmbed(
            overrideName,
            overrideName + "_second",
        );
        append(overrideFirst, overrideSecond);
        const overrideValue = {};
        const overrideGetter = () => overrideValue;
        try {
            Object.defineProperty(document, overrideName, {
                get: overrideGetter,
                configurable: true,
                enumerable: true,
            });
            behavior.canOverrideNativeProperty =
                namedDocument[overrideName] === overrideValue;
        } catch {
            // Some browsers reject replacing a native named property.
        }
        remove(overrideFirst, overrideSecond);
        Reflect.deleteProperty(document, overrideName);
    } catch {
        // Keep conservative defaults if the host object cannot be probed.
    } finally {
        for (const element of probeElements) {
            element.remove();
        }
    }

    nativeDocumentNamedAccessBehavior = behavior;
    return behavior;
}

/**
 * Find native elements which participate in Document named access for a name.
 * Ruffle elements are tracked separately because their custom-element names
 * are not part of the browser's native named-access algorithm.
 *
 * @param name - The name to find.
 * @returns The matching native elements.
 */
function getNativeDocumentNamedAccessElements(name: string): HTMLElement[] {
    return Array.from(
        document.querySelectorAll<HTMLElement>(
            "embed, form, iframe, img, object",
        ),
    ).filter((element) => {
        const elementName = element.getAttribute("name");
        return (
            elementName === name ||
            (element.localName === "object" && element.id === name) ||
            (element.localName === "img" &&
                element.id === name &&
                elementName !== null &&
                elementName !== "")
        );
    });
}

/**
 * Get the current elements represented by a document named accessor, in tree
 * order. Querying on demand keeps both the accessor and previously returned
 * collections live as the document changes.
 *
 * @param name - The name whose elements should be resolved.
 * @returns The matching elements in tree order.
 */
function getDocumentNamedAccessElements(name: string): HTMLElement[] {
    const elements = new Set(getNativeDocumentNamedAccessElements(name));

    for (const element of documentNamedAccessElements.get(name) ?? []) {
        if (element.getRootNode() === document) {
            elements.add(element);
        }
    }

    return Array.from(elements).sort((a, b) => {
        const position = a.compareDocumentPosition(b);
        if (position & Node.DOCUMENT_POSITION_DISCONNECTED) {
            return 0;
        }
        if (position & Node.DOCUMENT_POSITION_FOLLOWING) {
            return -1;
        }
        if (position & Node.DOCUMENT_POSITION_PRECEDING) {
            return 1;
        }
        return 0;
    });
}

/**
 * Parse a property name as an HTMLCollection index.
 *
 * @param property - The property name to parse.
 * @returns The numeric index, or null if the property is not an index.
 */
function documentNamedAccessIndex(property: string): number | null {
    if (!/^(0|[1-9][0-9]*)$/.test(property)) {
        return null;
    }

    const index = Number(property);
    return index < 0xffff_ffff ? index : null;
}

/**
 * Create a live HTMLCollection-compatible view over a resolver.
 *
 * @param resolveElements - Resolves the elements in the collection.
 * @returns A live collection view.
 */
function makeDocumentNamedAccessCollection(
    resolveElements: () => HTMLElement[],
): HTMLCollectionOf<HTMLElement> {
    const base = Object.create(
        HTMLCollection.prototype,
    ) as HTMLCollectionOf<HTMLElement>;
    const behavior = getNativeDocumentNamedAccessBehavior();
    const placeholders = new Set<string>();

    const item = (index: number): HTMLElement | null =>
        resolveElements()[index] ?? null;
    const namedItem = (name: string): HTMLElement | null => {
        if (!name) {
            return null;
        }
        return (
            resolveElements().find(
                (element) =>
                    element.id === name ||
                    element.getAttribute("name") === name,
            ) ?? null
        );
    };
    const iterator = function* (): Iterator<HTMLElement> {
        yield* resolveElements();
    };
    const virtualValue = (property: string): HTMLElement | undefined => {
        const index = documentNamedAccessIndex(property);
        if (index !== null) {
            return resolveElements()[index];
        }
        if (
            property.length === 0 ||
            (Reflect.has(base, property) && !placeholders.has(property))
        ) {
            return undefined;
        }
        return namedItem(property) ?? undefined;
    };
    const isVisibleNamedProperty = (
        property: PropertyKey,
    ): property is string =>
        typeof property === "string" &&
        property.length > 0 &&
        documentNamedAccessIndex(property) === null &&
        (placeholders.has(property) || !Reflect.has(base, property)) &&
        namedItem(property) !== null;
    const clearStalePlaceholder = (property: string): void => {
        if (placeholders.has(property) && !virtualValue(property)) {
            placeholders.delete(property);
            Reflect.deleteProperty(base, property);
        }
    };
    const clearStalePlaceholders = (): void => {
        for (const property of [...placeholders]) {
            clearStalePlaceholder(property);
        }
    };
    const ensurePlaceholder = (property: string): void => {
        if (
            placeholders.has(property) ||
            Reflect.getOwnPropertyDescriptor(base, property)
        ) {
            return;
        }
        const index = documentNamedAccessIndex(property);
        Object.defineProperty(base, property, {
            get: () => virtualValue(property),
            enumerable: index !== null,
            configurable: true,
        });
        placeholders.add(property);
    };

    return new Proxy(base, {
        get(target, property, receiver) {
            if (typeof property === "string") {
                const index = documentNamedAccessIndex(property);
                if (index !== null) {
                    const element = resolveElements()[index];
                    if (element) {
                        return element;
                    }
                }
                if (placeholders.has(property)) {
                    const element = virtualValue(property);
                    if (element) {
                        return element;
                    }
                    clearStalePlaceholder(property);
                }
            }

            // Real own properties take precedence over named properties and
            // the interface prototype, just as they do on a legacy platform
            // object.
            if (Reflect.getOwnPropertyDescriptor(target, property)) {
                return Reflect.get(target, property, receiver);
            }
            if (property === "length") {
                return resolveElements().length;
            }
            if (property === "item") {
                return item;
            }
            if (property === "namedItem") {
                return namedItem;
            }
            if (property === Symbol.iterator) {
                return iterator;
            }
            if (isVisibleNamedProperty(property)) {
                return namedItem(property) ?? undefined;
            }
            return Reflect.get(target, property, receiver);
        },
        has(target, property) {
            if (typeof property === "string") {
                const index = documentNamedAccessIndex(property);
                if (index !== null && index < resolveElements().length) {
                    return true;
                }
                if (isVisibleNamedProperty(property)) {
                    return true;
                }
                clearStalePlaceholder(property);
            }
            return Reflect.has(target, property);
        },
        ownKeys(target) {
            clearStalePlaceholders();
            const elements = resolveElements();
            const keys: (string | symbol)[] = elements.map((_, index) =>
                String(index),
            );
            const keySet = new Set<string | symbol>(keys);
            const namedProperties = new Set<string>();

            for (const element of elements) {
                if (element.id) {
                    namedProperties.add(element.id);
                }
                const name = element.getAttribute("name");
                if (name) {
                    namedProperties.add(name);
                }
            }

            // LegacyUnenumerableNamedProperties still exposes named keys to
            // Reflect.ownKeys(), but not to Object.keys().
            for (const name of namedProperties) {
                if (
                    documentNamedAccessIndex(name) === null &&
                    !keySet.has(name) &&
                    isVisibleNamedProperty(name)
                ) {
                    keys.push(name);
                    keySet.add(name);
                }
            }

            // Include ordinary expando properties after indexed and named
            // properties, preserving symbols as well.
            for (const key of Reflect.ownKeys(target)) {
                if (!keySet.has(key)) {
                    keys.push(key);
                    keySet.add(key);
                }
            }
            return keys;
        },
        getOwnPropertyDescriptor(target, property) {
            if (typeof property === "string") {
                const index = documentNamedAccessIndex(property);
                if (index !== null) {
                    const element = resolveElements()[index];
                    if (element) {
                        return {
                            value: element,
                            writable: false,
                            enumerable: true,
                            configurable: true,
                        };
                    }
                } else if (isVisibleNamedProperty(property)) {
                    const element = namedItem(property);
                    if (element) {
                        return {
                            value: element,
                            writable: false,
                            enumerable: false,
                            configurable: true,
                        };
                    }
                }
                clearStalePlaceholder(property);
            }
            return Reflect.getOwnPropertyDescriptor(target, property);
        },
        set(target, property, value) {
            if (typeof property === "string") {
                const index = documentNamedAccessIndex(property);
                if (index !== null) {
                    return index < resolveElements().length
                        ? behavior.collectionIndexedSetReturnsTrue
                        : behavior.collectionUnsupportedIndexedSetReturnsTrue;
                }
                if (isVisibleNamedProperty(property)) {
                    return behavior.collectionNamedSetReturnsTrue;
                }
                clearStalePlaceholder(property);
            }
            return Reflect.set(target, property, value, target);
        },
        defineProperty(target, property, descriptor) {
            if (typeof property === "string") {
                const index = documentNamedAccessIndex(property);
                if (index !== null) {
                    if (index >= resolveElements().length) {
                        return behavior.collectionUnsupportedIndexedDefineReturnsTrue;
                    }
                    if (!behavior.collectionIndexedDefineReturnsTrue) {
                        return false;
                    }
                    ensurePlaceholder(property);
                    return true;
                }
                if (isVisibleNamedProperty(property)) {
                    if (!behavior.collectionNamedDefineReturnsTrue) {
                        return false;
                    }
                    ensurePlaceholder(property);
                    return true;
                }
                clearStalePlaceholder(property);
            }
            return Reflect.defineProperty(target, property, descriptor);
        },
        deleteProperty(target, property) {
            if (typeof property === "string") {
                const index = documentNamedAccessIndex(property);
                if (index !== null) {
                    if (index < resolveElements().length) {
                        return false;
                    }
                    clearStalePlaceholder(property);
                    // Deleting an unsupported array index succeeds without
                    // deleting an ordinary expando with the same name.
                    return true;
                }
                if (isVisibleNamedProperty(property)) {
                    return false;
                }
                clearStalePlaceholder(property);
            }
            return Reflect.deleteProperty(target, property);
        },
        preventExtensions() {
            // Legacy platform objects must remain extensible.
            return false;
        },
    }) as HTMLCollectionOf<HTMLElement>;
}

/**
 * Check whether an existing own document property is the browser's native
 * named access result, rather than a property explicitly installed by a page.
 *
 * @param name - The name of the document property.
 * @returns Whether the property currently contains native named access.
 */
function isNativeDocumentNamedAccessProperty(name: string): boolean {
    const nativeElements = getNativeDocumentNamedAccessElements(name);
    const descriptor = Object.getOwnPropertyDescriptor(document, name);

    // A native Document named property is a data property whose value is
    // the matching native element. Browsers differ in how they expose its
    // writable, enumerable, and configurable flags. If a page-owned expando
    // points to that same element, its descriptor will remain after removal
    // and is preserved when the observer retries this installation.
    if (!descriptor || !("value" in descriptor)) {
        return false;
    }

    const value = descriptor.value;
    if (
        nativeElements.length === 1 &&
        nativeElements[0]?.localName === "iframe" &&
        value === (nativeElements[0] as HTMLIFrameElement).contentWindow
    ) {
        return true;
    }

    if (value instanceof HTMLElement) {
        return nativeElements.includes(value);
    }

    if (value instanceof HTMLCollection) {
        const elements = Array.from(value);
        return (
            elements.length > 0 &&
            elements.every((element) =>
                nativeElements.includes(element as HTMLElement),
            )
        );
    }

    return false;
}

/**
 * Observe DOM changes while a native named property prevents installing a
 * Ruffle accessor. Once the native name disappears, the accessor can be added.
 */
function observeBlockedDocumentNamedAccessors(): void {
    if (documentNamedAccessMutationObserver) {
        return;
    }

    documentNamedAccessMutationObserver = new MutationObserver(() => {
        const names = new Set(documentNamedAccessBlockedNames);
        for (const name of documentNamedAccessElements.keys()) {
            names.add(name);
        }

        for (const name of names) {
            if (!documentNamedAccessElements.has(name)) {
                documentNamedAccessBlockedNames.delete(name);
                documentNamedAccessDeferredNativeDescriptors.delete(name);
                continue;
            }

            if (getNativeDocumentNamedAccessElements(name).length === 0) {
                // A native named property may be exposed as an own data
                // descriptor while its element is connected. If that exact
                // descriptor remains after removal, clear it before installing
                // the Ruffle accessor. Do not remove a property the page has
                // replaced in the meantime.
                const deferredDescriptor =
                    documentNamedAccessDeferredNativeDescriptors.get(name);
                const currentDescriptor = Object.getOwnPropertyDescriptor(
                    document,
                    name,
                );
                if (
                    deferredDescriptor &&
                    currentDescriptor &&
                    "value" in currentDescriptor &&
                    "value" in deferredDescriptor &&
                    currentDescriptor.value === deferredDescriptor.value &&
                    currentDescriptor.writable === false &&
                    currentDescriptor.configurable
                ) {
                    Reflect.deleteProperty(document, name);
                }
                documentNamedAccessDeferredNativeDescriptors.delete(name);
            }

            ensureDocumentNamedAccessor(name);
        }

        if (
            documentNamedAccessBlockedNames.size === 0 &&
            documentNamedAccessElements.size === 0
        ) {
            documentNamedAccessMutationObserver?.disconnect();
            documentNamedAccessMutationObserver = null;
        }
    });
    documentNamedAccessMutationObserver.observe(document, {
        attributes: true,
        attributeFilter: ["id", "name"],
        childList: true,
        subtree: true,
    });
}

/**
 * Stop observing DOM changes when no blocked document names remain.
 */
function stopObservingBlockedDocumentNamedAccessorsIfUnused(): void {
    if (
        documentNamedAccessBlockedNames.size === 0 &&
        documentNamedAccessElements.size === 0
    ) {
        documentNamedAccessMutationObserver?.disconnect();
        documentNamedAccessMutationObserver = null;
    }
}

/**
 * Compare a value read from Document with the expected native named-access
 * result for the same name.
 *
 * @param actual - The value exposed by Document.
 * @param expected - The expected single element, collection, or undefined.
 * @returns Whether the actual value matches the expected named-access value.
 */
function documentNamedAccessValueMatches(
    actual: unknown,
    expected: HTMLElement | HTMLCollectionOf<HTMLElement> | undefined,
): boolean {
    if (expected instanceof HTMLCollection) {
        return (
            actual instanceof HTMLCollection &&
            Array.from(actual).length === Array.from(expected).length &&
            Array.from(expected).every(
                (element, index) => Array.from(actual)[index] === element,
            )
        );
    }
    return actual === expected;
}

/**
 * Install a document accessor for a name currently used by a connected Ruffle
 * polyfill element. Native browser behavior is retained where the host object
 * cannot be overridden.
 *
 * @param name - The name to install.
 */
function ensureDocumentNamedAccessor(name: string): void {
    let getter = documentNamedAccessGetters.get(name);
    if (!getter) {
        getter = () => {
            const resolveElements = () => getDocumentNamedAccessElements(name);
            const elements = resolveElements();
            if (elements.length === 1) {
                return elements[0];
            }
            if (elements.length > 1) {
                return makeDocumentNamedAccessCollection(resolveElements);
            }
            return undefined;
        };
    }

    const behavior = getNativeDocumentNamedAccessBehavior();
    const nativeElements = getNativeDocumentNamedAccessElements(name);
    const descriptor = Object.getOwnPropertyDescriptor(document, name);
    const isNativeProperty = isNativeDocumentNamedAccessProperty(name);
    const pageExpando =
        descriptor &&
        !isNativeProperty &&
        "value" in descriptor &&
        descriptor.configurable
            ? descriptor
            : undefined;

    if (descriptor?.get === getter) {
        if (
            nativeElements.length > 0 &&
            !documentNamedAccessValueMatches(
                (document as unknown as Record<string, unknown>)[name],
                getter(),
            )
        ) {
            // A native named property may take precedence over an accessor
            // installed before the native element was connected.
            if (!behavior.canOverrideNativeProperty) {
                documentNamedAccessDeferredNativeDescriptors.set(
                    name,
                    descriptor,
                );
                documentNamedAccessBlockedNames.add(name);
                observeBlockedDocumentNamedAccessors();
                return;
            }
            try {
                const nativeAccessorDescriptor: PropertyDescriptor = {
                    get: getter,
                    configurable: true,
                    enumerable: true,
                };
                if (behavior.documentSetReturnsTrue) {
                    nativeAccessorDescriptor.set = function () {
                        // Native Document named-property assignment is a
                        // successful no-op in browsers that allow it.
                    };
                }
                Object.defineProperty(document, name, nativeAccessorDescriptor);
            } catch {
                documentNamedAccessBlockedNames.add(name);
                observeBlockedDocumentNamedAccessors();
                return;
            }
        }
        if (
            documentNamedAccessValueMatches(
                (document as unknown as Record<string, unknown>)[name],
                getter(),
            )
        ) {
            documentNamedAccessBlockedNames.delete(name);
            documentNamedAccessDeferredNativeDescriptors.delete(name);
            stopObservingBlockedDocumentNamedAccessorsIfUnused();
            return;
        }
    }

    if (descriptor && !isNativeProperty && !pageExpando) {
        // Preserve page-defined accessors and non-configurable properties.
        documentNamedAccessBlockedNames.delete(name);
        documentNamedAccessDeferredNativeDescriptors.delete(name);
        stopObservingBlockedDocumentNamedAccessorsIfUnused();
        return;
    }

    if (pageExpando && !behavior.overridesOwnProperties) {
        // Firefox gives an own Document expando precedence over a native
        // named property, so preserve that behavior for the polyfill too.
        documentNamedAccessBlockedNames.delete(name);
        documentNamedAccessDeferredNativeDescriptors.delete(name);
        stopObservingBlockedDocumentNamedAccessorsIfUnused();
        return;
    }

    if (
        nativeElements.length > 0 &&
        isNativeProperty &&
        !behavior.canOverrideNativeProperty
    ) {
        // Some browsers expose native named properties as non-overridable
        // legacy platform properties. Retry once the native name disappears.
        if (descriptor) {
            documentNamedAccessDeferredNativeDescriptors.set(name, descriptor);
        }
        documentNamedAccessBlockedNames.add(name);
        observeBlockedDocumentNamedAccessors();
        return;
    }

    const accessorDescriptor: PropertyDescriptor = {
        get: getter,
        configurable: true,
        enumerable: true,
    };
    if (behavior.documentSetReturnsTrue) {
        accessorDescriptor.set = function () {
            // Native Document named-property assignment is a successful no-op.
        };
    }

    try {
        Object.defineProperty(document, name, accessorDescriptor);
        const installedDescriptor = Object.getOwnPropertyDescriptor(
            document,
            name,
        );
        if (installedDescriptor?.get !== getter) {
            if (nativeElements.length > 0 && isNativeProperty) {
                if (descriptor) {
                    documentNamedAccessDeferredNativeDescriptors.set(
                        name,
                        descriptor,
                    );
                }
                documentNamedAccessBlockedNames.add(name);
                observeBlockedDocumentNamedAccessors();
            }
            return;
        }

        documentNamedAccessGetters.set(name, getter);
        documentNamedAccessBlockedNames.delete(name);
        documentNamedAccessDeferredNativeDescriptors.delete(name);
        stopObservingBlockedDocumentNamedAccessorsIfUnused();
    } catch {
        if (isNativeProperty && nativeElements.length > 0) {
            if (descriptor) {
                documentNamedAccessDeferredNativeDescriptors.set(
                    name,
                    descriptor,
                );
            }
            documentNamedAccessBlockedNames.add(name);
            observeBlockedDocumentNamedAccessors();
        }
    }
}

/**
 * Remove a Ruffle element from the registered set for a name.
 *
 * @param element - The element to remove.
 * @param name - The name to remove it from.
 */
function removeDocumentNamedAccessorElement(
    element: HTMLElement,
    name: string,
): void {
    const elements = documentNamedAccessElements.get(name);
    if (!elements) {
        return;
    }

    elements.delete(element);
    if (elements.size > 0) {
        ensureDocumentNamedAccessor(name);
        return;
    }

    documentNamedAccessElements.delete(name);
    documentNamedAccessBlockedNames.delete(name);
    documentNamedAccessDeferredNativeDescriptors.delete(name);
    stopObservingBlockedDocumentNamedAccessorsIfUnused();
    const getter = documentNamedAccessGetters.get(name);
    if (
        getter &&
        Object.getOwnPropertyDescriptor(document, name)?.get === getter
    ) {
        Reflect.deleteProperty(document, name);
    }
    documentNamedAccessGetters.delete(name);
}

/**
 * Synchronize a connected Ruffle polyfill element's name/id with document
 * named access. Embed elements participate through name; object elements
 * participate through both name and id.
 *
 * @param element - The Ruffle polyfill element to synchronize.
 */
export function updateDocumentNamedAccessors(element: HTMLElement): void {
    const nextNames = new Set<string>();
    if (element.getRootNode() === document) {
        const name = element.getAttribute("name");
        if (name) {
            nextNames.add(name);
        }
        if (element.nodeName === "OBJECT" && element.id) {
            nextNames.add(element.id);
        }
    }

    const previousNames =
        documentNamedAccessNames.get(element) ?? new Set<string>();

    for (const name of previousNames) {
        if (!nextNames.has(name)) {
            removeDocumentNamedAccessorElement(element, name);
        }
    }

    for (const name of nextNames) {
        if (!previousNames.has(name)) {
            let elements = documentNamedAccessElements.get(name);
            if (!elements) {
                elements = new Set<HTMLElement>();
                documentNamedAccessElements.set(name, elements);
            }
            elements.add(element);
        }
        ensureDocumentNamedAccessor(name);
    }

    if (nextNames.size > 0) {
        documentNamedAccessNames.set(element, nextNames);
        observeBlockedDocumentNamedAccessors();
    } else {
        documentNamedAccessNames.delete(element);
    }
}
