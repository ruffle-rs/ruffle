import { strict as assert } from "assert";
import { JSDOM } from "jsdom";
import { showPanicScreen } from "../src/internal/ui/panic";

describe("showPanicScreen", function () {
    it("moves focus into the details dialog and restores it when closed", function () {
        const dom = new JSDOM("", { url: "https://ruffle.example/" });
        const domGlobals = {
            document: dom.window.document,
            window: dom.window,
            Element: dom.window.Element,
            HTMLElement: dom.window.HTMLElement,
            Node: dom.window.Node,
            SVGElement: dom.window.SVGElement,
            DocumentFragment: dom.window.DocumentFragment,
            Text: dom.window.Text,
        };
        const previousGlobals = new Map<
            string,
            PropertyDescriptor | undefined
        >();
        for (const [name, value] of Object.entries(domGlobals)) {
            previousGlobals.set(
                name,
                Object.getOwnPropertyDescriptor(globalThis, name),
            );
            Object.defineProperty(globalThis, name, {
                configurable: true,
                writable: true,
                value,
            });
        }

        try {
            // Put the player-like host inside a closed shadow root. Document
            // focus events cannot expose descendants of this outer root.
            const outerHost = document.createElement("div");
            const outerShadow = outerHost.attachShadow({ mode: "closed" });
            const host = document.createElement("div");
            const shadow = host.attachShadow({ mode: "open" });
            const container = document.createElement("div");
            shadow.appendChild(container);
            outerShadow.appendChild(host);
            document.body.appendChild(outerHost);

            const errorArray = Object.assign(["# Error Info\n"], {
                stackIndex: -1,
                avmStackIndex: -1,
            });
            const cleanupFocusTrap = showPanicScreen(
                container,
                null,
                errorArray,
                undefined,
            );

            const detailsLink = shadow.getElementById(
                "panic-view-details",
            ) as HTMLAnchorElement;
            detailsLink.focus();
            detailsLink.click();

            const modal = shadow.getElementById("panic-details-modal")!;
            assert.equal(modal.classList.contains("hidden"), false);
            assert.equal(modal.getAttribute("role"), "dialog");
            assert.equal(modal.getAttribute("aria-modal"), "true");

            const closeButton = modal.querySelector(
                ".close-modal",
            ) as HTMLButtonElement;
            const copyButton = modal.querySelector(
                ".panic-copy-button",
            ) as HTMLButtonElement;
            const detailsText = modal.querySelector("textarea")!;
            assert.equal(shadow.activeElement, closeButton);

            // Focus outside this player remains independent, since the panic
            // overlay only covers this player.
            const outsideButton = document.createElement("button");
            document.body.appendChild(outsideButton);
            outsideButton.focus();
            assert.equal(document.activeElement, outsideButton);
            assert.equal(shadow.activeElement, null);

            // Focus moved elsewhere inside this player is still contained.
            detailsLink.focus();
            assert.equal(shadow.activeElement, closeButton);
            outsideButton.remove();

            copyButton.focus();
            // The focus trap listens on this player's shadow root, so it can
            // observe these control changes even inside a closed outer shadow root.
            assert.equal(shadow.activeElement, copyButton);
            const reverseTab = new dom.window.KeyboardEvent("keydown", {
                key: "Tab",
                shiftKey: true,
                bubbles: true,
                cancelable: true,
            });
            copyButton.dispatchEvent(reverseTab);
            assert.equal(reverseTab.defaultPrevented, true);
            assert.equal(shadow.activeElement, detailsText);

            const forwardTab = new dom.window.KeyboardEvent("keydown", {
                key: "Tab",
                bubbles: true,
                cancelable: true,
            });
            detailsText.dispatchEvent(forwardTab);
            assert.equal(forwardTab.defaultPrevented, true);
            assert.equal(shadow.activeElement, copyButton);

            const escape = new dom.window.KeyboardEvent("keydown", {
                key: "Escape",
                bubbles: true,
                cancelable: true,
            });
            copyButton.dispatchEvent(escape);
            assert.equal(escape.defaultPrevented, true);
            assert.equal(modal.classList.contains("hidden"), true);
            assert.equal(shadow.activeElement, detailsLink);

            // The cleanup owned by the player must release its shadow-root
            // focus listener when the player is disconnected.
            document.body.appendChild(outsideButton);
            detailsLink.click();
            assert.equal(modal.classList.contains("hidden"), false);
            cleanupFocusTrap();
            cleanupFocusTrap();
            outsideButton.focus();
            assert.equal(document.activeElement, outsideButton);
            assert.equal(shadow.activeElement, null);
            outsideButton.remove();
        } finally {
            for (const [name, descriptor] of previousGlobals) {
                if (descriptor) {
                    Object.defineProperty(globalThis, name, descriptor);
                } else {
                    Reflect.deleteProperty(globalThis, name);
                }
            }
            dom.window.close();
        }
    });
});
