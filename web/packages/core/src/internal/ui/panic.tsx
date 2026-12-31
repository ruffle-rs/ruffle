import { localizeElements, text, textAsParagraphs } from "../i18n.js";
import { createRef } from "tsx-dom";
import { buildInfo } from "../../build-info.js";
import { RUFFLE_ORIGIN } from "../constants.js";
import {
    InvalidOptionsError,
    InvalidSwfError,
    LoadBeginError,
    LoadRuffleWasmError,
    LoadSwfError,
} from "../errors.js";

interface PanicLink {
    type: "open_link";
    label: string;
    url: string;
}

interface PanicDetails {
    type: "show_details";
}

interface PanicCreateReport {
    type: "create_report";
}

type PanicAction = PanicLink | PanicDetails | PanicCreateReport;

/**
 * @returns False or the HTMLElement containing the actions to take upon panic
 *
 * @param obj An object containing all the info to include in the panic element
 * @param obj.action Which action to take
 * @param obj.showDetails The function that shows the details that led to the panic
 * @param obj.swfUrl The URL of the root SWF
 * @param obj.errorArray An array of errors
 * @param obj.errorText The text of the error message
 */
function createPanicAction({
    action,
    showDetails,
    errorArray,
    errorText,
    swfUrl,
}: {
    action: PanicAction;
    showDetails: () => void;
    swfUrl: URL | undefined | null;
    errorArray: ErrorArray;
    errorText: string;
}) {
    if (action.type === "show_details") {
        const onClick = (event: MouseEvent) => {
            event.preventDefault();
            showDetails();
        };
        return (
            <li>
                <a href="#" id="panic-view-details" onClick={onClick}>
                    {text("view-error-details")}
                </a>
            </li>
        );
    } else if (action.type === "open_link") {
        return (
            <li>
                <a href={action.url} target="_top">
                    {action.label}
                </a>
            </li>
        );
    } else {
        let url;
        if (document.location.protocol.includes("extension") && swfUrl) {
            url = swfUrl.href;
        } else {
            url = document.location.href;
        }

        // Remove query params for the issue title.
        url = url.split(/[?#]/, 1)[0]!;

        const issueTitle = `Error on ${url}`;
        let issueLink = `https://github.com/ruffle-rs/ruffle/issues/new?title=${encodeURIComponent(
            issueTitle,
        )}&template=error_report.md&labels=error-report&body=`;
        let issueBody = encodeURIComponent(errorText);
        if (
            errorArray.stackIndex > -1 &&
            String(issueLink + issueBody).length > 8195
        ) {
            // Strip the stack error from the array when the produced URL is way too long.
            // This should prevent "414 Request-URI Too Large" errors on GitHub.
            errorArray[errorArray.stackIndex] = null;
            if (errorArray.avmStackIndex > -1) {
                errorArray[errorArray.avmStackIndex] = null;
            }
            issueBody = encodeURIComponent(errorArray.join(""));
        }
        issueLink += issueBody;
        return (
            <li>
                <a href={issueLink} target="_top">
                    {text("report-bug")}
                </a>
            </li>
        );
    }
}

/**
 * @returns A boolean indicating if the build is over 6 months old
 */
function isBuildOutdated(): boolean {
    const buildDate = new Date(buildInfo.buildDate);
    const monthsPrior = new Date();
    monthsPrior.setMonth(monthsPrior.getMonth() - 6); // 6 months prior
    return monthsPrior > buildDate;
}

type ErrorArray = Array<string | null> & {
    stackIndex: number;
    avmStackIndex: number;
};

export const CommonActions = {
    OpenDemo: {
        type: "open_link",
        url: RUFFLE_ORIGIN + "/demo",
        label: text("ruffle-demo"),
    } as PanicAction,

    DownloadDesktop: {
        type: "open_link",
        url: RUFFLE_ORIGIN + "/downloads#desktop-app",
        label: text("ruffle-desktop"),
    } as PanicAction,

    UpdateRuffle: {
        type: "open_link",
        url: RUFFLE_ORIGIN + "/downloads",
        label: text("update-ruffle"),
    } as PanicAction,

    CreateReport: {
        type: "create_report",
    } as PanicAction,

    ShowDetails: {
        type: "show_details",
    } as PanicAction,

    createReportOrUpdate(): PanicAction {
        return isBuildOutdated() ? this.UpdateRuffle : this.CreateReport;
    },

    openWiki(page: string, label?: string): PanicAction {
        return {
            type: "open_link",
            url: `https://github.com/ruffle-rs/ruffle/wiki/${page}`,
            label: label ?? text("ruffle-wiki"),
        };
    },
};

/**
 * @returns An object containing the body of the error and the actions to take upon panic
 *
 * @param error The type of error that occurred
 */
function createPanicError(error: Error | null): {
    body: HTMLDivElement;
    actions: PanicAction[];
} {
    if (error instanceof LoadSwfError) {
        if (error.swfUrl && !error.swfUrl.protocol.includes("http")) {
            // Loading a swf on the `file:` protocol
            return {
                body: textAsParagraphs("error-file-protocol"),
                actions: [
                    CommonActions.OpenDemo,
                    CommonActions.DownloadDesktop,
                ],
            };
        }

        if (
            window.location.origin === error.swfUrl?.origin ||
            error.statusNotOk ||
            // The extension's internal player page is not restricted by CORS
            window.location.protocol.includes("extension")
        ) {
            return {
                body: textAsParagraphs("error-swf-fetch"),
                actions: [CommonActions.ShowDetails],
            };
        }

        // This is a selfhosted build of Ruffle that tried to make a cross-origin request
        return {
            body: textAsParagraphs("error-swf-cors"),
            actions: [
                CommonActions.openWiki("Using-Ruffle#configure-cors-header"),
                CommonActions.ShowDetails,
            ],
        };
    }

    if (error instanceof InvalidSwfError) {
        return {
            body: textAsParagraphs("error-invalid-swf"),
            actions: [CommonActions.ShowDetails],
        };
    }

    if (error instanceof LoadRuffleWasmError) {
        if (window.location.protocol === "file:") {
            // Loading the wasm from the `file:` protocol
            return {
                body: textAsParagraphs("error-file-protocol"),
                actions: [
                    CommonActions.OpenDemo,
                    CommonActions.DownloadDesktop,
                ],
            };
        }

        const message = String(error.cause.message).toLowerCase();
        if (message.includes("mime")) {
            // Self hosted: Cannot load `.wasm` file - incorrect MIME type
            return {
                body: textAsParagraphs("error-wasm-mime-type"),
                actions: [
                    CommonActions.openWiki(
                        "Using-Ruffle#configure-webassembly-mime-type",
                    ),
                    CommonActions.ShowDetails,
                ],
            };
        }

        if (
            message.includes("networkerror") ||
            message.includes("failed to fetch") ||
            message.includes("load failed")
        ) {
            // Self hosted: Cannot load `.wasm` file - CORS issues
            return {
                body: textAsParagraphs("error-wasm-cors"),
                actions: [
                    CommonActions.openWiki(
                        "Using-Ruffle#configure-cors-header",
                    ),
                    CommonActions.ShowDetails,
                ],
            };
        }

        if (message.includes("disallowed by embedder")) {
            // General error: Cannot load `.wasm` file - a native object / function is overridden
            return {
                body: textAsParagraphs("error-csp-conflict"),
                actions: [
                    CommonActions.openWiki("Using-Ruffle#configure-wasm-csp"),
                    CommonActions.ShowDetails,
                ],
            };
        }

        if (
            error.cause.name === "CompileError" &&
            message.includes("bad type")
        ) {
            // Self hosted: User has a browser without support for necessary WebAssembly extensions
            return {
                body: textAsParagraphs("error-wasm-unsupported-browser"),
                actions: [
                    CommonActions.openWiki("#web"),
                    CommonActions.ShowDetails,
                ],
            };
        }

        // When the WASM file is a 404 on Chromium there is this TypeError:
        // Failed to execute 'compile' on 'WebAssembly': HTTP status code is not ok
        if (
            error.cause.name === "CompileError" ||
            message.includes("failed to execute 'compile' on 'webassembly'")
        ) {
            // Self hosted: Cannot load `.wasm` file - incorrect configuration or missing files
            return {
                body: textAsParagraphs("error-wasm-invalid"),
                actions: [
                    CommonActions.openWiki(
                        "Using-Ruffle#addressing-a-compileerror",
                    ),
                    CommonActions.ShowDetails,
                ],
            };
        }

        if (
            (message.includes("could not download wasm module") ||
                message.includes("webassembly compilation aborted")) &&
            error.cause.name === "TypeError"
        ) {
            // Usually a transient network error or botched deployment
            return {
                body: textAsParagraphs("error-wasm-download"),
                actions: [CommonActions.ShowDetails],
            };
        }

        if (error.cause.name === "TypeError") {
            // Self hosted: Cannot load `.wasm` file - a native object / function is overridden
            const body = textAsParagraphs("error-javascript-conflict");
            if (isBuildOutdated()) {
                body.appendChild(
                    textAsParagraphs("error-javascript-conflict-outdated", {
                        buildDate: buildInfo.buildDate,
                    }),
                );
            }
            return {
                body,
                actions: [
                    CommonActions.createReportOrUpdate(),
                    CommonActions.ShowDetails,
                ],
            };
        }

        if (
            navigator.userAgent.includes("Edg") &&
            message.includes("webassembly is not defined")
        ) {
            // Self hosted: User has disabled WebAssembly in Microsoft Edge through the
            // "Enhance your Security on the web" setting.
            return {
                body: textAsParagraphs("error-wasm-disabled-on-edge"),
                actions: [
                    CommonActions.openWiki(
                        "Frequently-Asked-Questions-For-Users#edge-webassembly-error",
                        text("more-info"),
                    ),
                    CommonActions.ShowDetails,
                ],
            };
        }

        // Self hosted: Cannot load `.wasm` file - file not found
        return {
            body: textAsParagraphs("error-wasm-not-found"),
            actions: [
                CommonActions.openWiki("Using-Ruffle#configuration-options"),
                CommonActions.ShowDetails,
            ],
        };
    }

    if (error instanceof InvalidOptionsError) {
        // General error: Incorrect JavaScript configuration
        return {
            body: textAsParagraphs("error-javascript-config"),
            actions: [
                CommonActions.openWiki("Using-Ruffle#javascript-api"),
                CommonActions.ShowDetails,
            ],
        };
    }

    if (error instanceof LoadBeginError) {
        const message = String(error.message).toLowerCase();

        if (
            message.includes("is not a valid url") ||
            message.includes("invalid url") ||
            message.includes("invalid base url") ||
            message.includes("cannot be parsed as a url")
        ) {
            // TODO: Switch to `URL.canParse` when support improves
            let baseURIValid;
            try {
                new URL(document.baseURI);
                baseURIValid = true;
            } catch {
                baseURIValid = false;
            }

            if (!baseURIValid) {
                // Self hosted: document.baseURI is overridden and returns an invalid result
                return {
                    body: textAsParagraphs("error-javascript-conflict"),
                    actions: [CommonActions.ShowDetails],
                };
            } else {
                // General error: Invalid URL passed to Ruffle
                return {
                    body: textAsParagraphs("error-url-invalid"),
                    actions: [CommonActions.ShowDetails],
                };
            }
        }
    }

    return {
        body: textAsParagraphs("error-unknown", {
            buildDate: buildInfo.buildDate,
            outdated: String(isBuildOutdated()),
        }),
        actions: [
            CommonActions.createReportOrUpdate(),
            CommonActions.ShowDetails,
        ],
    };
}

/**
 *
 * @param container The container in which to append the panic screen
 * @param error The error that occurred
 * @param errorArray An array of info about the error
 * @param swfUrl The URL of the root SWF
 * @returns A function that removes the panic details focus trap
 */
export function showPanicScreen(
    container: HTMLElement,
    error: Error | null,
    errorArray: ErrorArray,
    swfUrl: URL | undefined,
) {
    const errorText = errorArray.join("");
    const { body, actions } = createPanicError(error);

    const detailsModal = createRef<HTMLDivElement>();
    const copyButton = createRef<HTMLButtonElement>();
    const focusRoot = container.getRootNode() as Document | ShadowRoot;
    let detailsReturnFocus: HTMLElement | null = null;
    let detailsFocusTrapActive = false;
    const keepFocusInDetails = () => {
        const modal = detailsModal.current;
        const activeElement = focusRoot.activeElement;
        if (
            !modal ||
            modal.classList.contains("hidden") ||
            (activeElement !== null && modal.contains(activeElement))
        ) {
            return;
        }

        modal
            .querySelector<HTMLButtonElement>(".close-modal")
            ?.focus({ preventScroll: true });
    };
    const connectDetailsFocusTrap = () => {
        if (detailsFocusTrapActive) {
            return;
        }

        // The panic overlay belongs to this player; do not steal focus from
        // another player or from the surrounding page.
        focusRoot.addEventListener("focusin", keepFocusInDetails, true);
        detailsFocusTrapActive = true;
    };
    const disconnectDetailsFocusTrap = () => {
        if (!detailsFocusTrapActive) {
            return;
        }

        focusRoot.removeEventListener("focusin", keepFocusInDetails, true);
        detailsFocusTrapActive = false;
    };
    const showDetails = () => {
        detailsReturnFocus = focusRoot.activeElement as HTMLElement | null;
        detailsModal.current!.classList.remove("hidden");
        connectDetailsFocusTrap();
        detailsModal
            .current!.querySelector<HTMLButtonElement>(".close-modal")
            ?.focus();
    };
    const hideDetails = () => {
        disconnectDetailsFocusTrap();
        detailsModal.current!.classList.add("hidden");
        const returnFocus = detailsReturnFocus;
        detailsReturnFocus = null;
        returnFocus?.focus();
    };
    const handleDetailsKeyDown = (event: KeyboardEvent) => {
        if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            hideDetails();
            return;
        }

        if (event.key !== "Tab" || event.defaultPrevented) {
            return;
        }

        const focusableElements = Array.from(
            detailsModal.current!.querySelectorAll<HTMLElement>(
                "button:not(:disabled), textarea:not(:disabled)",
            ),
        );
        const activeElement = (
            detailsModal.current!.getRootNode() as Document | ShadowRoot
        ).activeElement;

        if (focusableElements.length === 0) {
            event.preventDefault();
            detailsModal.current!.focus();
        } else if (
            event.shiftKey &&
            (activeElement === focusableElements[0] ||
                !detailsModal.current!.contains(activeElement))
        ) {
            event.preventDefault();
            focusableElements[focusableElements.length - 1]!.focus();
        } else if (
            !event.shiftKey &&
            (activeElement ===
                focusableElements[focusableElements.length - 1] ||
                !detailsModal.current!.contains(activeElement))
        ) {
            event.preventDefault();
            focusableElements[0]!.focus();
        }
    };

    container.textContent = "";
    container.appendChild(
        <div id="panic">
            <div id="panic-title">{text("panic-title")}</div>
            <div id="panic-body">{body}</div>
            <div id="panic-footer">
                <ul>
                    {actions.map((action) =>
                        createPanicAction({
                            action,
                            showDetails,
                            errorText,
                            errorArray,
                            swfUrl,
                        }),
                    )}
                </ul>
            </div>
            <div
                id="panic-details-modal"
                class="hidden"
                ref={detailsModal}
                role="dialog"
                data-i18n-aria-label-key="error-details-title"
            >
                <div id="panic-details-content">
                    <button
                        type="button"
                        class="panic-copy-button"
                        title="Copy to clipboard"
                        data-i18n-title-key="copy-to-clipboard"
                        aria-label="Copy error details"
                        data-i18n-aria-label-key="copy-error-details"
                        ref={copyButton}
                        onClick={() => {
                            if (!copyButton.current) {
                                return;
                            }
                            navigator.clipboard?.writeText(errorText);
                            copyButton.current.classList.add("copied");
                            setTimeout(() => {
                                copyButton.current?.classList.remove("copied");
                            }, 2000);
                        }}
                    ></button>
                    <button
                        type="button"
                        class="close-modal"
                        aria-label="Close"
                        data-i18n-aria-label-key="close-modal"
                        onClick={hideDetails}
                    ></button>
                    <textarea readOnly>{errorText}</textarea>
                </div>
            </div>
        </div>,
    );
    detailsModal.current!.addEventListener("keydown", handleDetailsKeyDown);
    localizeElements(container);

    // The player owns this shadow-root focus listener and releases it
    // when the custom element is disconnected.
    return disconnectDetailsFocusTrap;
}
