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
    private preparingForTabExit = false;
    private tabExitPrepared = false;
    private tabExitPreviousFocus: HTMLElement | null = null;
    private playerPointerCleanup: (() => void) | null = null;
    private readonly modalPreviousFocus = new WeakMap<
        HTMLDivElement,
        HTMLElement
    >();
    private modalFocusTrapCleanup: (() => void) | null = null;
    private panicFocusTrapCleanup: (() => void) | null = null;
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
    private contextMenuPreviousFocus: HTMLElement | null = null;
    // Preserve the original focus target while an item callback changes focus.
    private contextMenuActionInProgress = false;
    // Pointer clicks can move focus before their click event is dispatched.
    private contextMenuPointerDown = false;
    private contextMenuShortcutHandler?: (event: KeyboardEvent) => void;
    private contextMenuShortcutCleanup: (() => void) | null = null;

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
        });
        this.shadow.appendChild(ruffleShadowTemplate.content.cloneNode(true));

        this.dynamicStyles = this.shadow.getElementById(
            "dynamic-styles",
        ) as HTMLStyleElement;
        this.container = this.shadow.getElementById("container")!;
        // The host is the sequential tab stop; focus the inner container
        // programmatically when the host receives focus.
        this.element.addEventListener("focusin", (event: FocusEvent) => {
            if (
                this.preparingForTabExit ||
                this.tabExitPrepared ||
                this.playerPointerCleanup !== null
            ) {
                return;
            }

            // Only redirect focus when the host itself receives focus. Focus on
            // native controls inside the shadow root must remain on the control.
            if (event.composedPath()[0] === this.element) {
                // Clear stale pointer modality when keyboard navigation re-enters
                // the host after a pointer interaction has ended.
                this.element.classList.remove("pointer-focused");
                this.focusMovie();
            }
        });
        this.element.addEventListener(
            "keydown",
            () => {
                this.element.classList.remove("pointer-focused");
                // Focusing an already-focused host does not fire focusin again.
                // Restore movie focus on the next key unless focus was deliberately
                // moved to the host to let the browser leave the player.
                if (
                    !this.preparingForTabExit &&
                    !this.tabExitPrepared &&
                    !this.shadow.activeElement
                ) {
                    this.focusMovie();
                }
            },
            { capture: true },
        );
        this.element.addEventListener(
            "pointerdown",
            (event) => {
                const path = event.composedPath();
                this.contextMenuPointerDown = path.includes(
                    this.contextMenuElement,
                );
                const onMovieSurface =
                    path[0] === this.element ||
                    (path.includes(this.container) &&
                        path[0] !== this.virtualKeyboard);
                // Any pointer interaction inside the shadow tree can move focus
                // away from the hidden virtual keyboard. This includes custom
                // context-menu entries, which are siblings of the movie container.
                if (path.includes(this.shadow) || path[0] === this.element) {
                    this.element.classList.add("pointer-focused");
                    this.playerPointerCleanup?.();

                    // Listen on the owning document because a drag can be
                    // released on an element outside the player's host.
                    const ownerDocument = this.element.ownerDocument;
                    const ownerWindow = ownerDocument.defaultView;
                    const clear = () => {
                        if (this.playerPointerCleanup !== clear) {
                            return;
                        }
                        this.playerPointerCleanup = null;
                        this.contextMenuPointerDown = false;
                        ownerDocument.removeEventListener(
                            "pointerup",
                            clear,
                            true,
                        );
                        ownerDocument.removeEventListener(
                            "pointercancel",
                            clear,
                            true,
                        );
                        ownerWindow?.removeEventListener("blur", clear, true);
                    };
                    this.playerPointerCleanup = clear;
                    ownerDocument.addEventListener("pointerup", clear, true);
                    ownerDocument.addEventListener(
                        "pointercancel",
                        clear,
                        true,
                    );
                    ownerWindow?.addEventListener("blur", clear, true);

                    if (onMovieSurface) {
                        if (
                            !this.isVirtualKeyboardFocused() &&
                            !this.isMovieFocused()
                        ) {
                            this.focusMovie();
                        }
                        queueMicrotask(() => {
                            if (
                                this.playerPointerCleanup !== null &&
                                !this.isVirtualKeyboardFocused() &&
                                !this.isMovieFocused()
                            ) {
                                this.focusMovie();
                            }
                        });
                    }
                }
            },
            { capture: true },
        );
        this.playButton = this.shadow.getElementById("play-button")!;
        this.playButton.addEventListener("click", () => this.play());

        this.unmuteOverlay = this.shadow.getElementById("unmute-overlay")!;
        this.unmuteOverlay.addEventListener(
            "click",
            this.unmuteOverlayClicked.bind(this),
        );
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
        this.contextMenuOverlay.addEventListener("click", (event) => {
            if (event.target === this.contextMenuOverlay) {
                event.stopPropagation();
                this.hideContextMenu(true);
            }
        });
        this.contextMenuElement.addEventListener(
            "keydown",
            (event: KeyboardEvent) => {
                if (event.key === "Escape") {
                    event.preventDefault();
                    event.stopPropagation();
                    this.hideContextMenu(true);
                    return;
                }

                const menuItems = Array.from(
                    this.contextMenuElement.querySelectorAll<HTMLButtonElement>(
                        ".menu-item:not(:disabled)",
                    ),
                );
                if (menuItems.length === 0) {
                    return;
                }

                const activeIndex = menuItems.indexOf(
                    this.shadow.activeElement as HTMLButtonElement,
                );
                let nextIndex: number | null = null;
                switch (event.key) {
                    case "ArrowDown":
                        nextIndex =
                            activeIndex < 0
                                ? 0
                                : (activeIndex + 1) % menuItems.length;
                        break;
                    case "ArrowUp":
                        nextIndex =
                            activeIndex < 0
                                ? menuItems.length - 1
                                : (activeIndex - 1 + menuItems.length) %
                                  menuItems.length;
                        break;
                    case "Home":
                        nextIndex = 0;
                        break;
                    case "End":
                        nextIndex = menuItems.length - 1;
                        break;
                }

                if (nextIndex !== null) {
                    event.preventDefault();
                    event.stopPropagation();
                    menuItems[nextIndex]?.focus();
                }
            },
        );
        this.contextMenuElement.addEventListener(
            "focusout",
            (event: FocusEvent) => {
                const closeMenu = () => {
                    if (
                        this.contextMenuPointerDown ||
                        this.contextMenuOverlay.classList.contains("hidden")
                    ) {
                        return;
                    }

                    if (this.contextMenuActionInProgress) {
                        // The action callback may move focus before it completes.
                        // Keep the saved target until itemAction performs cleanup.
                        this.contextMenuOverlay.classList.add("hidden");
                    } else {
                        this.hideContextMenu();
                    }
                };

                const nextTarget = event.relatedTarget;
                if (
                    nextTarget instanceof Node &&
                    this.contextMenuElement.contains(nextTarget)
                ) {
                    return;
                }

                if (nextTarget instanceof Node) {
                    closeMenu();
                } else {
                    // Some browsers omit relatedTarget during focus changes
                    // within a shadow tree. Wait until the focus handoff has
                    // completed, then inspect the shadow root's actual focus.
                    queueMicrotask(() => {
                        const activeElement = this.shadow.activeElement;
                        if (
                            activeElement === null ||
                            !this.contextMenuElement.contains(activeElement)
                        ) {
                            closeMenu();
                        }
                    });
                }
            },
        );

        // Shift+F10 and the Context Menu key are the keyboard equivalents of
        // right-click. Listen on the document so the shortcut is still consumed
        // if the browser moves focus away while the context menu is open.
        const handleContextMenuShortcut = (event: KeyboardEvent) => {
            const isContextMenuShortcut =
                event.key === "ContextMenu" ||
                (event.key === "F10" && event.shiftKey);
            if (!isContextMenuShortcut) {
                return;
            }

            const menuVisible =
                !this.contextMenuOverlay.classList.contains("hidden");
            if (
                !menuVisible &&
                (!this.isPlayerFocused() || event.defaultPrevented)
            ) {
                return;
            }

            event.preventDefault();
            event.stopPropagation();

            // A shortcut pressed while the menu is open must not reach
            // the movie or invoke the browser's native context menu.
            if (menuVisible) {
                return;
            }

            // Don't open the context menu over a modal.
            if (
                this.shadow.querySelectorAll(".modal:not(.hidden)").length !== 0
            ) {
                return;
            }

            const focusedElement =
                (this.shadow.activeElement as HTMLElement | null) ??
                this.element;
            const rect = focusedElement.getBoundingClientRect();
            this.showContextMenu(
                new MouseEvent("contextmenu", {
                    bubbles: true,
                    cancelable: true,
                    clientX: rect.left + rect.width / 2,
                    clientY: rect.top + rect.height / 2,
                }),
                true,
            );
        };
        this.contextMenuShortcutHandler = handleContextMenuShortcut;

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
     * Returns the visible, enabled focusable descendants of a modal.
     *
     * @param modalElement The modal to inspect.
     * @returns The modal's focusable descendants in DOM order.
     */
    private modalFocusableElements(
        modalElement: HTMLDivElement,
    ): HTMLElement[] {
        return Array.from(
            modalElement.querySelectorAll<HTMLElement>(
                'a[href], area[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), iframe, video[controls], audio[controls], [contenteditable="true"], [tabindex]:not([tabindex="-1"])',
            ),
        ).filter(
            (element) =>
                !element.closest("[inert], [aria-hidden='true']") &&
                element.getClientRects().length > 0 &&
                getComputedStyle(element).visibility !== "hidden",
        );
    }

    private activeModal(): HTMLDivElement | null {
        const modals = this.shadow.querySelectorAll<HTMLDivElement>(
            ".modal:not(.hidden)",
        );
        return modals[modals.length - 1] ?? null;
    }

    private focusModal(modalElement: HTMLDivElement): void {
        const firstFocusable = this.modalFocusableElements(modalElement)[0];
        (firstFocusable ?? modalElement).focus({ preventScroll: true });
    }

    private restoreModalFocus(previousFocus: HTMLElement | null): void {
        if (
            previousFocus?.isConnected &&
            !previousFocus.closest(".hidden") &&
            previousFocus.getClientRects().length > 0
        ) {
            previousFocus.focus({ preventScroll: true });
        } else {
            this.focusMovie();
        }
    }

    private openModal(modalElement: HTMLDivElement, moveFocus = true): void {
        const root = this.element.getRootNode() as Document | ShadowRoot;
        const activeElement =
            (this.shadow.activeElement as HTMLElement | null) ??
            (root.activeElement as HTMLElement | null);
        const previousFocus =
            activeElement && this.contextMenuElement.contains(activeElement)
                ? this.contextMenuPreviousFocus
                : activeElement;

        this.modalPreviousFocus.set(
            modalElement,
            previousFocus ?? this.container,
        );
        modalElement.classList.remove("hidden");
        if (moveFocus) {
            this.focusModal(modalElement);
        }
    }

    /**
     * Hide a modal and restore the focus target saved when it was opened.
     *
     * This is shared by user dismissal and programmatic dismissal (for example,
     * after deleting a save), so both paths preserve the same focus behavior.
     *
     * @param modalElement The modal to hide.
     */
    private closeModal(modalElement: HTMLDivElement): void {
        if (modalElement.classList.contains("hidden")) {
            return;
        }

        const previousFocus = this.modalPreviousFocus.get(modalElement);
        this.modalPreviousFocus.delete(modalElement);
        modalElement.classList.add("hidden");

        const videoHolder = modalElement.querySelector("#video-holder");
        if (videoHolder) {
            videoHolder.textContent = "";
        }

        this.restoreModalFocus(previousFocus ?? null);
    }

    /**
     * Add functions to open and close a modal.
     *
     * @param modalElement The element containing the modal.
     */
    private addModalJavaScript(modalElement: HTMLDivElement): void {
        modalElement.tabIndex = -1;

        modalElement.addEventListener("keydown", (event: KeyboardEvent) => {
            if (this.activeModal() !== modalElement) {
                return;
            }

            if (event.key === "Escape") {
                event.preventDefault();
                event.stopPropagation();
                this.closeModal(modalElement);
                return;
            }

            if (event.key !== "Tab" || event.defaultPrevented) {
                return;
            }

            const focusable = this.modalFocusableElements(modalElement);
            const activeElement = this.shadow.activeElement;
            if (focusable.length === 0) {
                event.preventDefault();
                modalElement.focus({ preventScroll: true });
            } else if (
                event.shiftKey &&
                (activeElement === focusable[0] ||
                    !modalElement.contains(activeElement))
            ) {
                event.preventDefault();
                focusable[focusable.length - 1]!.focus({
                    preventScroll: true,
                });
            } else if (
                !event.shiftKey &&
                (activeElement === focusable[focusable.length - 1] ||
                    !modalElement.contains(activeElement))
            ) {
                event.preventDefault();
                focusable[0]!.focus({ preventScroll: true });
            }
        });

        modalElement.parentNode!.addEventListener("click", () =>
            this.closeModal(modalElement),
        );
        const modalArea = modalElement.querySelector(".modal-area");
        if (modalArea) {
            modalArea.addEventListener("click", (event) =>
                event.stopPropagation(),
            );
        }
        const closeModal = modalElement.querySelector(".close-modal");
        if (closeModal) {
            closeModal.addEventListener("click", () =>
                this.closeModal(modalElement),
            );
        }
    }

    /**
     * Start containing focus in native dialogs while the player is connected.
     */
    public connect(): void {
        // The document-level shortcut listener exists only while connected.
        this.attachContextMenuShortcutHandler();
        if (this.modalFocusTrapCleanup !== null) {
            return;
        }

        const supportedModals = [
            this.saveManager,
            this.volumeControls,
            this.videoModal,
            this.hardwareAccelerationModal,
            this.clipboardModal,
        ];
        const keepFocusInModal = () => {
            // Keep this trap local to the player. Its overlay only covers
            // this instance, so focus in another player or elsewhere on the
            // page must not be redirected back here.
            const modalElement = this.activeModal();
            if (!modalElement || !supportedModals.includes(modalElement)) {
                return;
            }

            const activeElement = this.shadow.activeElement;
            if (
                activeElement !== null &&
                modalElement.contains(activeElement)
            ) {
                return;
            }

            this.focusModal(modalElement);
        };
        // One listener is sufficient: only the topmost open dialog contains
        // focus, and all dialogs belong to this player's shadow tree.
        this.shadow.addEventListener("focusin", keepFocusInModal, true);
        this.modalFocusTrapCleanup = () => {
            this.shadow.removeEventListener("focusin", keepFocusInModal, true);
        };
    }

    /**
     * Stop this player's shadow-root focus listeners when it is disconnected.
     */
    public disconnect(): void {
        this.modalFocusTrapCleanup?.();
        this.modalFocusTrapCleanup = null;
        this.panicFocusTrapCleanup?.();
        this.panicFocusTrapCleanup = null;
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
        const volumeMuteIcon = volumeControlsModal.querySelector(
            "#volume-mute",
        ) as HTMLButtonElement;
        const volumeIcons = [
            volumeControlsModal.querySelector(
                "#volume-min",
            ) as HTMLButtonElement,
            volumeControlsModal.querySelector(
                "#volume-mid",
            ) as HTMLButtonElement,
            volumeControlsModal.querySelector(
                "#volume-max",
            ) as HTMLButtonElement,
        ];
        const volumeSlider = volumeControlsModal.querySelector(
            "#volume-slider",
        ) as HTMLInputElement;
        const volumeSliderText = volumeControlsModal.querySelector(
            "#volume-slider-text",
        ) as HTMLSpanElement;

        const setVolumeIcon = (): HTMLButtonElement => {
            if (this.volumeSettings.isMuted) {
                volumeMuteIcon.style.display = "inline-block";
                volumeIcons.forEach((icon) => {
                    icon.style.display = "none";
                });
                return volumeMuteIcon;
            } else {
                volumeMuteIcon.style.display = "none";
                const iconIndex = Math.round(this.volumeSettings.volume / 50);
                volumeIcons.forEach((icon, i) => {
                    icon.style.display =
                        i === iconIndex ? "inline-block" : "none";
                });
                return volumeIcons[iconIndex]!;
            }
        };

        // Set the controls to the current settings.
        volumeSlider.disabled = this.volumeSettings.isMuted;
        volumeSlider.valueAsNumber = this.volumeSettings.volume;
        volumeSliderText.textContent = volumeSlider.value + "%";
        setVolumeIcon();

        // The visible icon is a button. Its accessible name describes the action
        // it performs, not the current volume state.
        volumeMuteIcon.addEventListener("click", () => {
            const wasFocused = this.shadow.activeElement === volumeMuteIcon;
            this.volumeSettings.isMuted = false;
            volumeSlider.disabled = false;
            this.instance?.set_volume(this.volumeSettings.get_volume());
            const nextButton = setVolumeIcon();
            if (wasFocused) {
                nextButton.focus({ preventScroll: true });
            }
        });
        volumeIcons.forEach((icon) => {
            icon.addEventListener("click", () => {
                const wasFocused = this.shadow.activeElement === icon;
                this.volumeSettings.isMuted = true;
                volumeSlider.disabled = true;
                this.instance?.set_volume(this.volumeSettings.get_volume());
                setVolumeIcon();
                if (wasFocused) {
                    volumeMuteIcon.focus({ preventScroll: true });
                }
            });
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
        this.attachContextMenuShortcutHandler();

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
        this.contextMenuShortcutCleanup?.();
        this.contextMenuShortcutCleanup = null;
        this.playerPointerCleanup?.();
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
            const hadFocus = this.shadow.activeElement === this.playButton;
            this.instance.play();
            this.playButton.style.display = "none";
            if (hadFocus) {
                this.focusMovie();
            }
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
                        this.closeModal(this.saveManager);
                    }
                    return;
                }
                if (replace) {
                    localStorage.setItem(solKey, b64SolData);
                } else {
                    localStorage.removeItem(solKey);
                }
                this.populateSaves();
                this.closeModal(this.saveManager);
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
                    <button
                        type="button"
                        class="save-option"
                        id="download-save"
                        title={text("save-download")}
                        aria-label={text("save-download")}
                        onClick={() =>
                            saveFile(
                                base64ToBlob(
                                    solData,
                                    "application/octet-stream",
                                ),
                                solName + ".sol",
                            )
                        }
                    ></button>
                </td>
                <td>
                    <input
                        type="file"
                        accept=".sol"
                        class="replace-save"
                        id={"replace-save-" + rowKey}
                        onChange={(ev) => this.replaceSOL(ev, rowKey)}
                    />
                    <button
                        type="button"
                        class="save-option"
                        id="replace-save"
                        title={text("save-replace")}
                        aria-label={text("save-replace")}
                        onClick={() =>
                            this.shadow
                                .getElementById("replace-save-" + rowKey)
                                ?.click()
                        }
                    ></button>
                </td>
                <td>
                    <button
                        type="button"
                        class="save-option"
                        id="delete-save"
                        title={text("save-delete")}
                        aria-label={text("save-delete")}
                        onClick={() => this.deleteSave(rowKey)}
                    ></button>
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
        // Hovering the player must not steal focus from an unrelated page control.
        this.openModal(this.hardwareAccelerationModal, this.isPlayerFocused());
    }

    /**
     * Opens the save manager.
     */
    private async openSaveManager(): Promise<void> {
        this.populateSaves();
        this.openModal(this.saveManager);
    }

    /**
     * Opens the volume controls.
     */
    private openVolumeControls(): void {
        this.openModal(this.volumeControls);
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

    /**
     * Focus the movie container without creating another sequential tab stop.
     */
    private focusMovie(): void {
        this.tabExitPrepared = false;
        this.tabExitPreviousFocus = null;
        // This must be focusable even before WASM sets up the player.
        this.container.tabIndex = -1;
        this.container.focus({ preventScroll: true });
    }

    /**
     * Move focus to the host so the browser can perform reverse Tab navigation
     * out of the shadow tree.
     */
    public prepareForTabExit(): void {
        this.preparingForTabExit = true;
        this.tabExitPrepared = true;
        try {
            this.tabExitPreviousFocus = this.shadow
                .activeElement as HTMLElement | null;
            this.tabExitPreviousFocus?.blur();
            this.element.focus({ preventScroll: true });
        } finally {
            this.preparingForTabExit = false;
        }
    }

    /**
     * Finish the handoff after all synchronous keydown listeners have run.
     * Restore the previous shadow focus only when a later page listener cancels
     * the browser's reverse Tab navigation.
     *
     * @param event The keydown event that initiated the focus handoff.
     */
    public finishTabExit(event: KeyboardEvent): void {
        // The visible play and unmute overlays are native tab stops before the
        // movie. Reverse Tab from either one should return to the movie rather
        // than leaving the player's shadow tree.
        if (
            this.tabExitPreviousFocus === this.playButton ||
            this.tabExitPreviousFocus === this.unmuteOverlay
        ) {
            event.preventDefault();
            this.focusMovie();
            return;
        }

        setTimeout(() => {
            if (!this.tabExitPrepared) {
                return;
            }

            // A page listener may cancel Tab while deliberately moving focus.
            // Restore the previous shadow focus only if focus is still on the
            // host, which is the temporary state created by prepareForTabExit.
            const shouldRestorePreviousFocus =
                event.defaultPrevented &&
                this.isPlayerFocused() &&
                !this.shadow.activeElement;
            const previousFocus = this.tabExitPreviousFocus;
            this.tabExitPrepared = false;
            this.tabExitPreviousFocus = null;

            if (!shouldRestorePreviousFocus) {
                return;
            }

            if (previousFocus && this.shadow.contains(previousFocus)) {
                previousFocus.focus({ preventScroll: true });
            }
            if (!this.shadow.activeElement) {
                this.focusMovie();
            }
        }, 0);
    }

    public isTabExitPrepared(): boolean {
        return this.tabExitPrepared;
    }

    public isPlayerPointerDown(): boolean {
        return this.playerPointerCleanup !== null;
    }

    protected isVirtualKeyboardFocused(): boolean {
        return this.shadow.activeElement === this.virtualKeyboard;
    }

    protected isMovieFocused(): boolean {
        const activeElement = this.shadow.activeElement;
        return (
            this.isPlayerFocused() &&
            activeElement !== null &&
            activeElement !== this.playButton &&
            activeElement !== this.unmuteOverlay &&
            this.container.contains(activeElement)
        );
    }

    /**
     * Whether a visible play or unmute overlay should be reachable through
     * the browser's sequential Tab navigation before returning to the movie.
     *
     * @returns Whether either overlay button is visible and enabled.
     */
    public hasVisibleOverlayButton(): boolean {
        return [this.playButton, this.unmuteOverlay].some((button) => {
            const style = getComputedStyle(button);
            return (
                !button.hasAttribute("disabled") &&
                style.display !== "none" &&
                style.visibility !== "hidden" &&
                button.getClientRects().length > 0
            );
        });
    }

    protected isPlayerFocused(): boolean {
        const root = this.element.getRootNode() as Document | ShadowRoot;
        return root.activeElement === this.element;
    }

    /**
     * Whether the active element is first in the sequential order of Ruffle's shadow UI.
     *
     * This selector-based approximation covers the current shadow template. If the
     * template gains slots or nested shadow components, replace it with traversal
     * of the flattened focus-navigation scopes instead of extending this selector.
     *
     * @returns Whether the active element is the first sequential tab stop.
     */
    public isFirstTabStopInPlayerShadowRoot(): boolean {
        const activeElement = this.shadow.activeElement as HTMLElement | null;
        if (!activeElement) {
            return false;
        }

        const tabStops = Array.from(
            this.shadow.querySelectorAll<HTMLElement>("*"),
        ).filter((element) => {
            return (
                element.tabIndex >= 0 &&
                !element.matches(":disabled") &&
                !element.closest("[inert]") &&
                element.getClientRects().length > 0 &&
                getComputedStyle(element).visibility !== "hidden"
            );
        });

        // Positive tabindex values precede the normal (zero) tab order.
        // querySelectorAll already provides tree order within each group.
        tabStops.sort((left, right) => {
            const leftIndex =
                left.tabIndex > 0 ? left.tabIndex : Number.POSITIVE_INFINITY;
            const rightIndex =
                right.tabIndex > 0 ? right.tabIndex : Number.POSITIVE_INFINITY;
            return leftIndex - rightIndex;
        });

        return tabStops[0] === activeElement;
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

    private attachContextMenuShortcutHandler(): void {
        const handler = this.contextMenuShortcutHandler;
        if (!handler || this.contextMenuShortcutCleanup) {
            return;
        }

        const ownerDocument = this.element.ownerDocument;
        ownerDocument.addEventListener("keydown", handler, true);
        this.contextMenuShortcutCleanup = () => {
            ownerDocument.removeEventListener("keydown", handler, true);
        };
    }

    private showContextMenu(
        event: MouseEvent | PointerEvent,
        keyboard = false,
    ): void {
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
        if (event.type === "contextmenu" || keyboard) {
            // A keyboard invocation uses a synthetic event to share the menu
            // positioning logic. It must not imply that the browser supports
            // native contextmenu events (notably Safari on iOS).
            if (event.type === "contextmenu" && !keyboard) {
                this.contextMenuSupported = true;
            }
            document.documentElement.addEventListener(
                "click",
                () => this.hideContextMenu(),
                {
                    once: true,
                },
            );
        } else {
            document.documentElement.addEventListener(
                "pointerup",
                () => this.hideContextMenu(),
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
                    <li role="none">
                        <button
                            type="button"
                            role={
                                checked === undefined
                                    ? "menuitem"
                                    : "menuitemcheckbox"
                            }
                            aria-checked={
                                checked === undefined
                                    ? undefined
                                    : String(checked)
                            }
                            class={{
                                "menu-item": true,
                                disabled: enabled === false,
                                checked: checked === true,
                            }}
                            data-text={text}
                            disabled={enabled === false}
                            tabIndex={-1}
                        >
                            {text}
                        </button>
                    </li>
                ) as HTMLElement;
                this.contextMenuElement.appendChild(menuItem);

                if (enabled !== false) {
                    let actionInvoked = false;
                    const itemAction = async (event: MouseEvent) => {
                        if (actionInvoked) {
                            return;
                        }
                        actionInvoked = true;

                        // Prevent right-clicks from displaying the browser context menu.
                        event.preventDefault();

                        // Prevent the menu from being destroyed.
                        // It's required when we're dealing with async callbacks,
                        // as the async callback may still use the menu in the future.
                        event.stopPropagation();

                        this.contextMenuActionInProgress = true;
                        try {
                            await onClick(event);
                        } finally {
                            this.contextMenuActionInProgress = false;
                            // Keyboard activation may move focus before the callback
                            // finishes. Restore it unless the action opened a modal.
                            this.hideContextMenu(event.detail === 0);
                        }
                    };

                    // Handle activation on the menu row so clicks anywhere
                    // within the row trigger the item.
                    menuItem.addEventListener("click", itemAction);
                    if (this.contextMenuSupported && !keyboard) {
                        menuItem.addEventListener("contextmenu", itemAction);
                    } else if (!keyboard) {
                        // Touch browsers may activate long-press menu items on
                        // pointerup instead of producing a click.
                        menuItem.addEventListener("pointerup", itemAction);
                    }
                }
            }
        }

        this.contextMenuOverlay.classList.remove("hidden");
        const activeElement = this.shadow.activeElement as HTMLElement | null;
        this.contextMenuPreviousFocus =
            activeElement && activeElement !== (this.virtualKeyboard as Element)
                ? activeElement
                : this.container;
        this.contextMenuElement
            .querySelector<HTMLButtonElement>(".menu-item:not(:disabled)")
            ?.focus({ preventScroll: true });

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

    private hideContextMenu(restoreFocus = false): void {
        const activeElement = this.shadow.activeElement;
        const hasOpenModal =
            this.shadow.querySelectorAll(".modal:not(.hidden)").length !== 0;
        const shouldRestoreFocus =
            !hasOpenModal &&
            (this.contextMenuElement.contains(activeElement) || restoreFocus);
        const previousFocus = this.contextMenuPreviousFocus;
        this.contextMenuPreviousFocus = null;

        this.instance?.clear_custom_menu_items();
        this.contextMenuOverlay.classList.add("hidden");

        if (shouldRestoreFocus) {
            if (previousFocus?.isConnected) {
                previousFocus.focus({ preventScroll: true });
            } else {
                this.focusMovie();
            }
        }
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
            const hadFocus = this.shadow.activeElement === this.unmuteOverlay;
            if (this.audioState() !== "running") {
                const audioContext = this.instance.audio_context();
                if (audioContext) {
                    audioContext.resume();
                }
            }
            this.unmuteOverlay.style.display = "none";
            if (hadFocus) {
                this.focusMovie();
            }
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
        this.panicFocusTrapCleanup?.();
        this.panicFocusTrapCleanup = showPanicScreen(
            this.container,
            originalError,
            errorArray,
            this.swfUrl,
        );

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
            this.openModal(this.videoModal);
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
            this.openModal(this.clipboardModal);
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
