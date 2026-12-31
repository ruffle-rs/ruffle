import {
    assertNoMoreTraceOutput,
    clearTraceOutput,
    expectTraceOutput,
    getTraceOutput,
    injectRuffleAndWait,
    openTest,
    playAndMonitor,
    waitForPlayerToLoad,
} from "../../utils.js";
import { expect } from "chai";
import { Key } from "webdriverio";
import { Player, Setup } from "ruffle-core";

async function focusElement(element: WebdriverIO.Element) {
    await browser.execute((el) => {
        el.focus();
    }, element);
}

async function isActiveElement(element: WebdriverIO.Element) {
    return await browser.execute(
        (el) => document.activeElement === el,
        element,
    );
}

describe("Tab focus navigation", () => {
    it("forwards keyboard input when focused before initialization", async () => {
        await openTest(
            browser,
            "integration_tests/tab_focus_navigation",
            "index_pre_focused.html",
        );
        await injectRuffleAndWait(browser);

        // Focus the player before loading begins, so its focusin event occurs
        // before the WASM instance installs its focus-management handlers.
        const containerFocusedBeforeInitialization = await browser.execute(
            async () => {
                const ruffle = (
                    window.RufflePlayer as Setup.PublicAPI
                ).newest()!;
                const player = ruffle.createPlayer();
                player.id = "player";
                document.getElementById("playerContainer")!.appendChild(player);
                player.focus();
                const containerIsFocused =
                    player.shadowRoot?.activeElement?.id === "container";
                await (player as Player.PlayerElement)
                    .ruffle()
                    .load(
                        new URL(
                            "tab_ordering_custom_basic.swf",
                            window.location.href,
                        ).href,
                    );
                return containerIsFocused;
            },
        );
        expect(containerFocusedBeforeInitialization).to.equal(true);

        const player = await browser.$("#player").getElement();
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);
        await clearTraceOutput(browser, player);

        await browser.keys("Tab");
        const tabTrace = await getTraceOutput(browser, player, 4);
        expect(tabTrace.slice(0, 3)).to.deep.equal([
            "Tab pressed",
            "Focus changed",
            "  old: _level0.text1",
        ]);
        expect(tabTrace).to.have.length(4);
        const nextFocus = tabTrace[3] ?? "";
        expect(nextFocus.startsWith("  new: _level0.")).to.equal(true);
        expect(nextFocus).not.to.equal("  new: _level0.text1");
        expect(await isActiveElement(player)).to.equal(true);
    });

    it("preserves SWF order and yields focus at both ends", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);
        await clearTraceOutput(browser, player);

        const before = await browser.$("#beforeElement").getElement();
        const after = await browser.$("#afterElement").getElement();
        const authorTabIndex = await browser.execute(() => {
            return document.querySelector<HTMLElement>("#negativeTabIndex")
                ?.tabIndex;
        });
        const polyfillTabIndex = await browser.execute((element) => {
            return element.tabIndex;
        }, player);
        const containerTabIndex = await browser.execute((element) => {
            return element.shadowRoot?.querySelector<HTMLElement>("#container")
                ?.tabIndex;
        }, player);

        // The host is the only sequential tab stop. Its shadow container is
        // focused programmatically so browser navigation can leave either end.
        expect(polyfillTabIndex).to.equal(0);
        expect(containerTabIndex).to.equal(-1);
        expect(authorTabIndex).to.equal(-1);

        await focusElement(before);
        await browser.keys("Tab");
        expect(await isActiveElement(player)).to.equal(true);

        // A key released while a native control is focused must not remain
        // pressed in Flash when focus returns to the movie.
        await browser.execute((element) => {
            const shadow = element.shadowRoot;
            const virtualKeyboard = shadow?.querySelector(
                "#virtual-keyboard",
            ) as HTMLInputElement | null;
            const modal = Array.from(
                shadow?.querySelectorAll<HTMLElement>(".modal") ?? [],
            ).at(-1);
            modal?.classList.remove("hidden");
            const closeButton = modal?.querySelector(
                ".close-modal",
            ) as HTMLButtonElement | null;

            element.focus();
            virtualKeyboard?.focus();
            window.dispatchEvent(
                new KeyboardEvent("keydown", {
                    key: "Shift",
                    code: "ShiftLeft",
                    keyCode: 16,
                    bubbles: true,
                }),
            );
            closeButton?.focus();
            window.dispatchEvent(
                new KeyboardEvent("keyup", {
                    key: "Shift",
                    code: "ShiftLeft",
                    keyCode: 16,
                    bubbles: true,
                }),
            );
            // Close the modal before returning focus to the virtual keyboard.
            // The open dialog correctly contains focus within its own controls.
            closeButton?.click();
            virtualKeyboard?.focus();
            window.dispatchEvent(
                new KeyboardEvent("keydown", {
                    key: "Tab",
                    code: "Tab",
                    keyCode: 9,
                    bubbles: true,
                }),
            );
            window.dispatchEvent(
                new KeyboardEvent("keyup", {
                    key: "Tab",
                    code: "Tab",
                    keyCode: 9,
                    bubbles: true,
                }),
            );
        }, player);
        await expectTraceOutput(browser, player, [
            "Tab pressed",
            "Focus changed",
            "  old: null",
            "  new: _level0.text3",
        ]);

        await browser.keys("Tab");
        await expectTraceOutput(browser, player, [
            "Tab pressed",
            "Focus changed",
            "  old: _level0.text3",
            "  new: _level0.text2",
        ]);
        await browser.keys("Tab");
        await expectTraceOutput(browser, player, [
            "Tab pressed",
            "Focus changed",
            "  old: _level0.text2",
            "  new: _level0.text5",
        ]);
        await browser.keys("Tab");
        await expectTraceOutput(browser, player, [
            "Tab pressed",
            "Focus changed",
            "  old: _level0.text5",
            "  new: _level0.text6",
        ]);
        await browser.keys("Tab");
        await expectTraceOutput(browser, player, ["Tab pressed"]);
        expect(await isActiveElement(after)).to.equal(true);

        // Keep Shift held while the first Tab moves focus into the player.
        // The following Tab must still use the browser's Shift modifier state,
        // even though the original Shift keydown happened outside the player.
        await browser.keys([Key.Shift, Key.Tab, Key.Tab]);
        expect(await isActiveElement(player)).to.equal(true);
        await expectTraceOutput(browser, player, [
            "Tab pressed",
            "Focus changed",
            "  old: null",
            "  new: _level0.text6",
        ]);
        for (const [oldFocus, newFocus] of [
            ["_level0.text6", "_level0.text5"],
            ["_level0.text5", "_level0.text2"],
            ["_level0.text2", "_level0.text3"],
        ]) {
            await browser.keys([Key.Shift, Key.Tab]);
            await expectTraceOutput(browser, player, [
                "Tab pressed",
                "Focus changed",
                `  old: ${oldFocus}`,
                `  new: ${newFocus}`,
            ]);
        }

        await browser.keys([Key.Shift, Key.Tab]);
        await expectTraceOutput(browser, player, ["Tab pressed"]);
        expect(await isActiveElement(before)).to.equal(true);
    });

    it("allows Tab to enter and leave a polyfilled embed without an author tabindex", async () => {
        await openTest(
            browser,
            "integration_tests/tab_focus_navigation",
            "index_embed.html",
        );
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);
        await clearTraceOutput(browser, player);

        const before = await browser.$("#beforeElement").getElement();
        const after = await browser.$("#afterElement").getElement();
        const polyfillTabIndex = await browser.execute((element) => {
            return element.tabIndex;
        }, player);
        const containerTabIndex = await browser.execute((element) => {
            return element.shadowRoot?.querySelector<HTMLElement>("#container")
                ?.tabIndex;
        }, player);

        // The host is the only sequential tab stop. Its shadow container is
        // focused programmatically so browser navigation can leave either end.
        expect(polyfillTabIndex).to.equal(0);
        expect(containerTabIndex).to.equal(-1);

        await focusElement(before);
        await browser.keys("Tab");
        expect(await isActiveElement(player)).to.equal(true);

        await browser.keys("Tab");
        await expectTraceOutput(browser, player, [
            "Tab pressed",
            "Focus changed",
            "  old: null",
            "  new: _level0.text3",
        ]);
        for (const [oldFocus, newFocus] of [
            ["_level0.text3", "_level0.text2"],
            ["_level0.text2", "_level0.text5"],
            ["_level0.text5", "_level0.text6"],
        ]) {
            await browser.keys("Tab");
            await expectTraceOutput(browser, player, [
                "Tab pressed",
                "Focus changed",
                `  old: ${oldFocus}`,
                `  new: ${newFocus}`,
            ]);
        }

        await browser.keys("Tab");
        await expectTraceOutput(browser, player, ["Tab pressed"]);
        expect(await isActiveElement(after)).to.equal(true);
    });

    it("lets Flash KeyPress handlers take precedence over Tab navigation", async () => {
        await openTest(
            browser,
            "integration_tests/tab_focus_navigation",
            "index_keypress.html",
        );
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed: null -> _level0.button1",
        ]);
        await clearTraceOutput(browser, player);

        await focusElement(await browser.$("#beforeElement").getElement());
        await browser.keys("Tab");
        expect(await isActiveElement(player)).to.equal(true);

        await browser.keys("Tab");
        await expectTraceOutput(browser, player, [
            "button.onKeyDown: 9",
            "Tab pressed",
            "Focus changed: _level0.button1 -> _level0.button2",
            "button.onKeyUp: 9",
        ]);

        await browser.keys("Escape");
        await expectTraceOutput(browser, player, [
            "button.onKeyDown: 27",
            "===== Escape pressed",
            "Focus changed: null -> _level0.button1",
            "button.onKeyUp: 27",
        ]);

        await browser.keys("Tab");
        await expectTraceOutput(browser, player, [
            "button.onKeyDown: 9",
            "Tab pressed",
            "keyPress 3 tab",
            "button.onKeyUp: 9",
        ]);
        expect(await isActiveElement(player)).to.equal(true);
    });

    it("clears forwarded keys when the browser window loses focus", async () => {
        await openTest(
            browser,
            "integration_tests/tab_focus_navigation",
            "index_keypress.html",
        );
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed: null -> _level0.button1",
        ]);
        await clearTraceOutput(browser, player);

        await browser.action("key").down("a").perform(true);
        await expectTraceOutput(browser, player, ["button.onKeyDown: 65"]);
        await clearTraceOutput(browser, player);

        // Simulate the window losing focus while the key is still held. The
        // player itself remains the active element so this exercises the
        // window-blur path independently of an ordinary focusout event.
        await browser.execute(() => {
            window.dispatchEvent(new Event("blur"));
        });
        await browser.pause(50);

        // The browser can regain window focus while the same player and movie
        // container remain focused, without dispatching another DOM focusin.
        await browser.execute(() => {
            window.dispatchEvent(new Event("focus"));
        });
        await browser.pause(50);
        await clearTraceOutput(browser, player);

        // The keyup must no longer be forwarded to Flash after window blur.
        await browser.action("key").up("a").perform();
        await assertNoMoreTraceOutput(browser, player);

        // A fresh keypress must be delivered after focus returns. The core's
        // key state must not retain the key that was held across the blur.
        await browser.keys("a");
        await expectTraceOutput(browser, player, [
            "button.onKeyDown: 65",
            "button.onKeyUp: 65",
        ]);
    });

    it("resets SWF focus after releasing a pointer outside the player", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);
        await clearTraceOutput(browser, player);

        const after = await browser.$("#afterElement").getElement();
        await browser.execute((element) => {
            element.dispatchEvent(
                new PointerEvent("pointerdown", {
                    bubbles: true,
                    composed: true,
                    pointerId: 1,
                }),
            );
            document.body.dispatchEvent(
                new PointerEvent("pointerup", {
                    bubbles: true,
                    pointerId: 1,
                }),
            );
        }, player);

        // Moving focus away after the external pointerup must be treated as a
        // genuine player blur, rather than an in-player pointer transition.
        await focusElement(after);
        await focusElement(player);
        await clearTraceOutput(browser, player);

        await browser.keys("Tab");
        await expectTraceOutput(browser, player, [
            "Tab pressed",
            "Focus changed",
            "  old: null",
            "  new: _level0.text3",
        ]);
    });

    it("reconciles focus loss when focus leaves during a pointer interaction", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);
        await clearTraceOutput(browser, player);

        const after = await browser.$("#afterElement").getElement();
        await browser.execute((element) => {
            element.dispatchEvent(
                new PointerEvent("pointerdown", {
                    bubbles: true,
                    composed: true,
                    pointerId: 1,
                }),
            );
        }, player);

        // Focus can leave the player before the tracked pointer is released.
        await focusElement(after);
        await browser.execute(() => {
            document.body.dispatchEvent(
                new PointerEvent("pointerup", {
                    bubbles: true,
                    pointerId: 1,
                }),
            );
        });
        await browser.pause(50);

        await focusElement(player);
        await clearTraceOutput(browser, player);
        await browser.keys("Tab");
        await expectTraceOutput(browser, player, [
            "Tab pressed",
            "Focus changed",
            "  old: null",
            "  new: _level0.text3",
        ]);
    });

    it("keeps native dialog focus within a closed enclosing shadow root", async () => {
        await openTest(
            browser,
            "integration_tests/tab_focus_navigation",
            "index_nested_shadow.html",
        );
        await injectRuffleAndWait(browser);

        const focusedControlStayedActive = await browser.execute(async () => {
            const host = document.getElementById("shadowHost")!;
            const outerRoot = host.attachShadow({ mode: "closed" });
            const ruffle = (window.RufflePlayer as Setup.PublicAPI).newest()!;
            const player = ruffle.createPlayer();
            outerRoot.appendChild(player);
            await (player as Player.PlayerElement)
                .ruffle()
                .load(
                    new URL(
                        "tab_ordering_custom_basic.swf",
                        window.location.href,
                    ).href,
                );

            const shadow = player.shadowRoot!;
            const modal = shadow.querySelector(
                "#hardware-acceleration-modal",
            ) as HTMLElement;
            modal.classList.remove("hidden");

            const closeButton = modal.querySelector(
                ".close-modal",
            ) as HTMLButtonElement;
            const link = modal.querySelector("a[href]") as HTMLAnchorElement;
            closeButton.focus();
            link.focus();

            return shadow.activeElement === link;
        });
        expect(focusedControlStayedActive).to.equal(true);
    });

    it("forwards keyboard input when nested inside another shadow root", async () => {
        await openTest(
            browser,
            "integration_tests/tab_focus_navigation",
            "index_nested_shadow.html",
        );
        await injectRuffleAndWait(browser);

        await browser.execute(async () => {
            const host = document.getElementById("shadowHost")!;
            const shadowRoot = host.attachShadow({ mode: "open" });
            const ruffle = (window.RufflePlayer as Setup.PublicAPI).newest()!;
            const player = ruffle.createPlayer();
            player.id = "player";
            shadowRoot.appendChild(player);
            await (player as Player.PlayerElement)
                .ruffle()
                .load(
                    new URL(
                        "tab_ordering_custom_basic.swf",
                        window.location.href,
                    ).href,
                );
        });
        const player = await (
            await browser.$("#shadowHost").shadow$("#player")
        ).getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);
        await clearTraceOutput(browser, player);

        const before = await browser.$("#beforeElement").getElement();
        await focusElement(before);
        await browser.keys("Tab");

        const playerHasFocus = await browser.execute((element) => {
            const root = element.getRootNode() as ShadowRoot;
            return root.activeElement === element;
        }, player);
        expect(playerHasFocus).to.equal(true);

        await browser.keys("Escape");
        await expectTraceOutput(browser, player, ["Escape pressed"]);
    });
    it("keeps reverse Tab within native dialog controls", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);

        const closeButtonHasFocus = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector(
                "#hardware-acceleration-modal",
            ) as HTMLElement;
            const closeButton = modal.querySelector(
                ".close-modal",
            ) as HTMLButtonElement;
            modal.classList.remove("hidden");
            closeButton.focus();
            return shadow.activeElement === closeButton;
        }, player);
        expect(closeButtonHasFocus).to.equal(true);

        await browser.keys([Key.Shift, Key.Tab]);
        const linkHasFocus = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector(
                "#hardware-acceleration-modal",
            ) as HTMLElement;
            return shadow.activeElement === modal.querySelector("a[href]");
        }, player);
        expect(linkHasFocus).to.equal(true);
    });

    it("wraps reverse Tab within an open volume dialog", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);

        const closeButtonHasFocus = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector(
                "#volume-controls-modal",
            ) as HTMLElement;
            modal.classList.remove("hidden");
            const closeButton = modal.querySelector(
                ".close-modal",
            ) as HTMLButtonElement;
            closeButton.focus();
            return shadow.activeElement === closeButton;
        }, player);
        expect(closeButtonHasFocus).to.equal(true);

        // Reverse traversal from the close button visits the slider and
        // volume button, then wraps back to the close button.
        await browser.keys([Key.Shift, Key.Tab]);
        const sliderHasFocus = await browser.execute((element) => {
            return (
                element.shadowRoot?.activeElement ===
                element.shadowRoot?.querySelector("#volume-slider")
            );
        }, player);
        expect(sliderHasFocus).to.equal(true);

        await browser.keys([Key.Shift, Key.Tab]);
        const muteButtonHasFocus = await browser.execute((element) => {
            const active = element.shadowRoot
                ?.activeElement as HTMLElement | null;
            return (
                active?.id === "volume-mute" ||
                active?.id === "volume-min" ||
                active?.id === "volume-mid" ||
                active?.id === "volume-max"
            );
        }, player);
        expect(muteButtonHasFocus).to.equal(true);

        await browser.keys([Key.Shift, Key.Tab]);
        const closeButtonHasFocusAgain = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector(
                "#volume-controls-modal",
            ) as HTMLElement;
            return shadow.activeElement === modal.querySelector(".close-modal");
        }, player);
        expect(closeButtonHasFocusAgain).to.equal(true);
    });

    it("does not activate a keyboard-opened menu item on a contextmenu event", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);

        // First establish native contextmenu support. This makes pointer-opened
        // menus install their per-item contextmenu activation handlers.
        await browser.execute((element) => {
            const container = element.shadowRoot!.querySelector("#container")!;
            const rect = container.getBoundingClientRect();
            container.dispatchEvent(
                new MouseEvent("contextmenu", {
                    bubbles: true,
                    cancelable: true,
                    composed: true,
                    clientX: rect.left + 20,
                    clientY: rect.top + 20,
                }),
            );
        }, player);
        const pointerMenuOpened = await browser.execute((element) => {
            return !element
                .shadowRoot!.querySelector("#context-menu-overlay")!
                .classList.contains("hidden");
        }, player);
        expect(pointerMenuOpened).to.equal(true);
        await browser.keys("Escape");

        // Firefox can dispatch a native contextmenu event after Shift+F10 has
        // opened the custom menu and moved focus to its first item. That event
        // must not be mistaken for activation of the focused item.
        await browser.keys([Key.Shift, Key.F10]);
        const stateAfterContextMenu = await browser.execute(async (element) => {
            const shadow = element.shadowRoot!;
            const menu = shadow.querySelector("#context-menu-overlay")!;
            const items = Array.from(
                shadow.querySelectorAll<HTMLButtonElement>(
                    "#context-menu .menu-item:not(:disabled)",
                ),
            );
            const firstItem = items[0]!;
            firstItem.dispatchEvent(
                new MouseEvent("contextmenu", {
                    bubbles: true,
                    cancelable: true,
                    composed: true,
                    button: 0,
                    buttons: 0,
                    detail: 0,
                }),
            );
            await Promise.resolve();

            return {
                visible: !menu.classList.contains("hidden"),
                firstItemFocused: shadow.activeElement === firstItem,
            };
        }, player);
        expect(stateAfterContextMenu).to.deep.equal({
            visible: true,
            firstItemFocused: true,
        });

        await browser.keys("Escape");
    });

    it("makes a pointer-opened context menu keyboard-accessible", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);

        // Simulate the contextmenu event generated by a physical right-click.
        await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const container = shadow.querySelector("#container")!;
            const rect = container.getBoundingClientRect();
            container.dispatchEvent(
                new MouseEvent("contextmenu", {
                    bubbles: true,
                    cancelable: true,
                    composed: true,
                    clientX: rect.left + 20,
                    clientY: rect.top + 20,
                }),
            );
        }, player);

        const openedMenu = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const menu = shadow.querySelector("#context-menu-overlay")!;
            const items = Array.from(
                shadow.querySelectorAll<HTMLButtonElement>(
                    "#context-menu .menu-item:not(:disabled)",
                ),
            );
            return {
                visible: !menu.classList.contains("hidden"),
                activeIndex: items.indexOf(
                    shadow.activeElement as HTMLButtonElement,
                ),
            };
        }, player);
        expect(openedMenu).to.deep.equal({
            visible: true,
            activeIndex: 0,
        });

        await browser.keys("ArrowDown");
        const secondItemFocused = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const items = Array.from(
                shadow.querySelectorAll<HTMLButtonElement>(
                    "#context-menu .menu-item:not(:disabled)",
                ),
            );
            return shadow.activeElement === items[1];
        }, player);
        expect(secondItemFocused).to.equal(true);

        // Some browsers omit relatedTarget during focus changes inside a
        // shadow tree. The menu must remain open when focus is still on one
        // of its descendants after such a focusout event.
        const menuStayedOpenWithoutRelatedTarget = await browser.execute(
            async (element) => {
                const shadow = element.shadowRoot!;
                const items = Array.from(
                    shadow.querySelectorAll<HTMLButtonElement>(
                        "#context-menu .menu-item:not(:disabled)",
                    ),
                );
                const blurredItem = shadow.activeElement as HTMLButtonElement;
                const nextItem = items[0]!;
                nextItem.focus();
                blurredItem.dispatchEvent(
                    new FocusEvent("focusout", {
                        bubbles: true,
                        composed: true,
                        relatedTarget: null,
                    }),
                );
                await Promise.resolve();

                const menu = shadow.querySelector("#context-menu-overlay")!;
                return (
                    !menu.classList.contains("hidden") &&
                    shadow.activeElement === nextItem
                );
            },
            player,
        );
        expect(menuStayedOpenWithoutRelatedTarget).to.equal(true);

        // The browser may target a keyboard shortcut at the document even
        // while a pointer-opened context menu is visible. It must not reach
        // the movie's window-level keyboard handler or dismiss the menu.
        const shortcutWhileMenuOpen = await browser.execute((element) => {
            let reachedWindow = false;
            const onKeydown = (event: KeyboardEvent) => {
                if (event.key === "F10") {
                    reachedWindow = true;
                }
            };
            window.addEventListener("keydown", onKeydown);
            document.body.dispatchEvent(
                new KeyboardEvent("keydown", {
                    key: "F10",
                    shiftKey: true,
                    bubbles: true,
                    cancelable: true,
                    composed: true,
                }),
            );
            window.removeEventListener("keydown", onKeydown);

            const shadow = element.shadowRoot!;
            return {
                menuVisible: !shadow
                    .querySelector("#context-menu-overlay")!
                    .classList.contains("hidden"),
                reachedWindow,
            };
        }, player);
        expect(shortcutWhileMenuOpen).to.deep.equal({
            menuVisible: true,
            reachedWindow: false,
        });

        // A focused menu item must also consume a real keyboard shortcut.
        await browser.keys([Key.Shift, Key.F10]);
        await browser.execute((element) => {
            const overlay = element.shadowRoot!.querySelector(
                "#context-menu-overlay",
            )!;
            overlay.dispatchEvent(
                new MouseEvent("click", {
                    bubbles: true,
                    cancelable: true,
                    composed: true,
                }),
            );
        }, player);

        const dismissedMenu = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            return {
                visible: !shadow
                    .querySelector("#context-menu-overlay")!
                    .classList.contains("hidden"),
                movieFocused:
                    shadow.activeElement === shadow.querySelector("#container"),
            };
        }, player);
        expect(dismissedMenu).to.deep.equal({
            visible: false,
            movieFocused: true,
        });

        await browser.keys([Key.Shift, Key.F10]);
        const reopenedMenu = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const items = Array.from(
                shadow.querySelectorAll<HTMLButtonElement>(
                    "#context-menu .menu-item:not(:disabled)",
                ),
            );
            return {
                visible: !shadow
                    .querySelector("#context-menu-overlay")!
                    .classList.contains("hidden"),
                activeIndex: items.indexOf(
                    shadow.activeElement as HTMLButtonElement,
                ),
            };
        }, player);
        expect(reopenedMenu).to.deep.equal({
            visible: true,
            activeIndex: 0,
        });
        await browser.keys("Escape");
    });

    it("does not steal page focus when the hardware-acceleration warning opens on hover", async function () {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);

        const before = await browser.$("#beforeElement").getElement();
        await focusElement(before);
        await browser.execute((element) => {
            element.shadowRoot!.querySelector("#container")!.dispatchEvent(
                new MouseEvent("mouseover", {
                    bubbles: true,
                    composed: true,
                }),
            );
        }, player);

        const warningVisible = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector("#hardware-acceleration-modal")!;
            return !modal.classList.contains("hidden");
        }, player);
        // The warning is only shown when the browser selects a CPU adapter.
        if (!warningVisible) {
            this.skip();
        }

        expect(await isActiveElement(before)).to.equal(true);

        // Once the player itself receives focus, the already-open warning
        // should contain focus in its close button.
        await focusElement(player);
        const warningHasFocus = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const closeButton = shadow.querySelector(
                "#hardware-acceleration-modal .close-modal",
            );
            return shadow.activeElement === closeButton;
        }, player);
        expect(warningHasFocus).to.equal(true);
    });

    it("activates entries in a pointer-opened context menu", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);

        // Dispatch the contextmenu event used for a pointer invocation. The
        // menu item itself is activated with a real browser pointer click.
        await browser.execute((element) => {
            const container = element.shadowRoot!.querySelector("#container")!;
            const rect = container.getBoundingClientRect();
            container.dispatchEvent(
                new MouseEvent("contextmenu", {
                    bubbles: true,
                    cancelable: true,
                    composed: true,
                    clientX: rect.left + 20,
                    clientY: rect.top + 20,
                }),
            );
        }, player);
        const menu = await player.shadow$("#context-menu");
        expect(await menu.isDisplayed()).to.equal(true);

        const volumeItem = await menu.$(
            './/button[contains(translate(normalize-space(.), "ABCDEFGHIJKLMNOPQRSTUVWXYZ", "abcdefghijklmnopqrstuvwxyz"), "volume")]',
        );
        expect(await volumeItem.isExisting()).to.equal(true);
        await volumeItem.click();

        const volumeModal = await player.shadow$("#volume-controls-modal");
        expect(await volumeModal.isDisplayed()).to.equal(true);
        expect(await menu.isDisplayed()).to.equal(false);

        // Pointer activation may focus the volume button, but it should not
        // display the keyboard-only focus outline.
        const pointerFocus = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const activeElement = shadow.activeElement as HTMLElement | null;
            return {
                activeId: activeElement?.id,
                outlineStyle: activeElement
                    ? getComputedStyle(activeElement).outlineStyle
                    : "",
                pointerFocused: element.classList.contains("pointer-focused"),
            };
        }, player);
        expect(pointerFocus).to.deep.equal({
            activeId: "volume-max",
            outlineStyle: "none",
            pointerFocused: true,
        });

        // Keyboard navigation into the close button restores its visible
        // focus indicator and clears pointer modality.
        await browser.keys("Tab");
        await browser.keys("Tab");
        const keyboardFocus = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const activeElement = shadow.activeElement as HTMLElement | null;
            return {
                closeButton: !!activeElement?.classList.contains("close-modal"),
                outlineStyle: activeElement
                    ? getComputedStyle(activeElement).outlineStyle
                    : "",
                pointerFocused: element.classList.contains("pointer-focused"),
            };
        }, player);
        expect(keyboardFocus).to.deep.equal({
            closeButton: true,
            outlineStyle: "solid",
            pointerFocused: false,
        });
    });

    it("shows a keyboard focus outline on the player", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);

        // Move focus away, then send a composed pointer event through the
        // shadow tree. This exercises Ruffle's pointer-modality handling without
        // depending on WebDriver's click targeting of an embedded object.
        const before = await browser.$("#beforeElement").getElement();
        await before.click();
        await browser.execute((element) => {
            const container = element.shadowRoot!.querySelector("#container")!;
            container.dispatchEvent(
                new PointerEvent("pointerdown", {
                    bubbles: true,
                    composed: true,
                    pointerId: 1,
                    pointerType: "mouse",
                }),
            );
            document.dispatchEvent(
                new PointerEvent("pointerup", {
                    bubbles: true,
                    pointerId: 1,
                    pointerType: "mouse",
                }),
            );
        }, player);
        const pointerFocused = await browser.execute(
            (element) => element.classList.contains("pointer-focused"),
            player,
        );
        expect(pointerFocused).to.equal(true);
        const pointerOutlineStyle = await browser.execute(
            (element) => getComputedStyle(element).outlineStyle,
            player,
        );
        expect(pointerOutlineStyle).to.equal("none");

        await focusElement(before);
        await browser.keys("Tab");

        const keyboardOutline = await browser.execute((element) => {
            const style = getComputedStyle(element);
            return {
                style: style.outlineStyle,
                width: style.outlineWidth,
                pointerFocused: element.classList.contains("pointer-focused"),
            };
        }, player);
        expect(keyboardOutline).to.deep.equal({
            style: "solid",
            width: "2px",
            pointerFocused: false,
        });
    });

    it("opens the save manager from the keyboard-accessible context menu", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);

        await browser.execute(() => {
            // A minimal valid SOL header is sufficient for the save manager to
            // include one row in its list.
            const solHeader =
                "\x00\xbf\x00\x00\x00\x00TCSO\x00\x04\x00\x00\x00\x00";
            localStorage.setItem(
                "https://example.com/keyboard-accessibility-test",
                btoa(solHeader),
            );
        }, player);

        await browser.execute(() => {
            const testWindow = window as Window & {
                sawF10AtWindow?: boolean;
                onF10Keydown?: (event: KeyboardEvent) => void;
            };
            testWindow.sawF10AtWindow = false;
            testWindow.onF10Keydown = (event) => {
                if (event.key === "F10") {
                    testWindow.sawF10AtWindow = true;
                }
            };
            window.addEventListener("keydown", testWindow.onF10Keydown);
        });

        await clearTraceOutput(browser, player);
        await focusElement(player);
        await browser.keys([Key.Shift, Key.F10]);
        const menu = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const menu = shadow.querySelector("#context-menu")!;
            const items = Array.from(
                shadow.querySelectorAll<HTMLButtonElement>(
                    "#context-menu .menu-item:not(:disabled)",
                ),
            );
            return {
                role: menu.getAttribute("role"),
                items: items.map((item) => item.textContent?.trim() ?? ""),
                activeIndex: items.indexOf(
                    shadow.activeElement as HTMLButtonElement,
                ),
            };
        }, player);
        expect(menu.role).to.equal("menu");
        expect(menu.activeIndex).to.equal(0);
        await browser.keys("Escape");
        const closedMenu = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            return {
                visible: !shadow
                    .querySelector("#context-menu-overlay")!
                    .classList.contains("hidden"),
                focusRestored:
                    shadow.activeElement === shadow.querySelector("#container"),
            };
        }, player);
        expect(closedMenu).to.deep.equal({
            visible: false,
            focusRestored: true,
        });

        await browser.keys([Key.Shift, Key.F10]);
        const reopenedMenu = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const items = Array.from(
                shadow.querySelectorAll<HTMLButtonElement>(
                    "#context-menu .menu-item:not(:disabled)",
                ),
            );
            return {
                visible: !shadow
                    .querySelector("#context-menu-overlay")!
                    .classList.contains("hidden"),
                activeIndex: items.indexOf(
                    shadow.activeElement as HTMLButtonElement,
                ),
                items: items.map((item) => item.textContent?.trim() ?? ""),
            };
        }, player);
        expect(reopenedMenu.visible).to.equal(true);
        expect(reopenedMenu.activeIndex).to.equal(0);
        const f10ReachedWindow = await browser.execute(() => {
            const testWindow = window as Window & {
                sawF10AtWindow?: boolean;
                onF10Keydown?: (event: KeyboardEvent) => void;
            };
            if (testWindow.onF10Keydown) {
                window.removeEventListener("keydown", testWindow.onF10Keydown);
            }
            const sawF10 = testWindow.sawF10AtWindow ?? false;
            delete testWindow.onF10Keydown;
            delete testWindow.sawF10AtWindow;
            return sawF10;
        });
        expect(f10ReachedWindow).to.equal(false);

        const saveManagerIndex = reopenedMenu.items.findIndex((item) =>
            item.toLowerCase().includes("manager"),
        );
        expect(saveManagerIndex).to.be.greaterThan(-1);
        for (let i = 0; i < saveManagerIndex; i++) {
            await browser.keys("ArrowDown");
        }
        await browser.keys("Enter");

        const actions = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector("#save-manager") as HTMLElement;
            const closeButton = modal.querySelector(".close-modal");
            const buttons = Array.from(
                shadow.querySelectorAll<HTMLElement>(
                    "#local-saves .save-option",
                ),
            );
            const result = {
                modalVisible: !modal.classList.contains("hidden"),
                closeButtonFocused: shadow.activeElement === closeButton,
                buttons: buttons.map((button) => ({
                    tagName: button.tagName,
                    tabIndex: button.tabIndex,
                    ariaLabel: button.getAttribute("aria-label"),
                })),
            };
            return result;
        }, player);

        expect(actions.modalVisible).to.equal(true);
        expect(actions.closeButtonFocused).to.equal(true);
        expect(actions.buttons).to.have.length(3);
        expect(actions.buttons.map((action) => action.tagName)).to.deep.equal([
            "BUTTON",
            "BUTTON",
            "BUTTON",
        ]);
        expect(
            actions.buttons.every((action) => action.tabIndex === 0),
        ).to.equal(true);
        expect(
            actions.buttons.every(
                (action) =>
                    typeof action.ariaLabel === "string" &&
                    action.ariaLabel.length > 0,
            ),
        ).to.equal(true);

        // Shift+F10 must still be consumed while a modal is open. The
        // context menu is unavailable in that state, but the shortcut must
        // not bubble to the window-level keyboard handler.
        await browser.execute(() => {
            const testWindow = window as Window & {
                sawF10AtWindow?: boolean;
                onF10Keydown?: (event: KeyboardEvent) => void;
            };
            testWindow.sawF10AtWindow = false;
            testWindow.onF10Keydown = (event) => {
                if (event.key === "F10") {
                    testWindow.sawF10AtWindow = true;
                }
            };
            window.addEventListener("keydown", testWindow.onF10Keydown);
        });
        await browser.keys([Key.Shift, Key.F10]);
        const modalShortcut = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const testWindow = window as Window & {
                sawF10AtWindow?: boolean;
                onF10Keydown?: (event: KeyboardEvent) => void;
            };
            if (testWindow.onF10Keydown) {
                window.removeEventListener("keydown", testWindow.onF10Keydown);
            }
            const f10ReachedWindow = testWindow.sawF10AtWindow ?? false;
            delete testWindow.onF10Keydown;
            delete testWindow.sawF10AtWindow;
            return {
                menuVisible: !shadow
                    .querySelector("#context-menu-overlay")!
                    .classList.contains("hidden"),
                f10ReachedWindow,
            };
        }, player);
        expect(modalShortcut).to.deep.equal({
            menuVisible: false,
            f10ReachedWindow: false,
        });

        // Closing the dialog should return focus to the movie.
        await browser.keys("Enter");
        const focusAfterModalClose = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector("#save-manager") as HTMLElement;
            return {
                hidden: modal.classList.contains("hidden"),
                movieFocused:
                    shadow.activeElement === shadow.querySelector("#container"),
            };
        }, player);
        expect(focusAfterModalClose).to.deep.equal({
            hidden: true,
            movieFocused: true,
        });

        // Deleting a save closes the modal programmatically. It must use the
        // same focus-restoration path as closing with the dialog's Close button.
        await browser.keys([Key.Shift, Key.F10]);
        const managerIndexForDelete = await browser.execute((element) => {
            const items = Array.from(
                element.shadowRoot!.querySelectorAll<HTMLButtonElement>(
                    "#context-menu .menu-item:not(:disabled)",
                ),
            );
            return items.findIndex((item) =>
                item.textContent?.toLowerCase().includes("manager"),
            );
        }, player);
        expect(managerIndexForDelete).to.be.greaterThan(-1);
        for (let i = 0; i < managerIndexForDelete; i++) {
            await browser.keys("ArrowDown");
        }
        await browser.keys("Enter");

        const deleteResult = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const key = "https://example.com/keyboard-accessibility-test";
            const originalConfirm = window.confirm;
            window.confirm = () => true;
            try {
                (
                    shadow.querySelector("#delete-save") as HTMLButtonElement
                ).click();
            } finally {
                window.confirm = originalConfirm;
            }
            const modal = shadow.querySelector("#save-manager") as HTMLElement;
            return {
                hidden: modal.classList.contains("hidden"),
                movieFocused:
                    shadow.activeElement === shadow.querySelector("#container"),
                saveRemoved: localStorage.getItem(key) === null,
            };
        }, player);
        expect(deleteResult).to.deep.equal({
            hidden: true,
            movieFocused: true,
            saveRemoved: true,
        });

        // Simulate an item callback that moves focus outside the player before
        // it resolves. The menu must retain its saved focus until the callback
        // finishes, then restore it so the shortcut remains available.
        await browser.execute(() => {
            const testWindow = window as Window & {
                sawF10AtWindow?: boolean;
                onF10Keydown?: (event: KeyboardEvent) => void;
                originalWindowOpen?: typeof window.open;
            };
            testWindow.sawF10AtWindow = false;
            testWindow.onF10Keydown = (event) => {
                if (event.key === "F10") {
                    testWindow.sawF10AtWindow = true;
                }
            };
            testWindow.originalWindowOpen = window.open;
            window.open = () => null;
            window.addEventListener("keydown", testWindow.onF10Keydown);
        });
        await browser.keys([Key.Shift, Key.F10]);
        const aboutIndex = await browser.execute((element) => {
            const items = Array.from(
                element.shadowRoot!.querySelectorAll<HTMLButtonElement>(
                    "#context-menu .menu-item:not(:disabled)",
                ),
            );
            const index = items.findIndex((item) =>
                item.textContent?.toLowerCase().includes("about ruffle"),
            );
            if (index >= 0) {
                items[index]?.addEventListener("click", () => {
                    document
                        .querySelector<HTMLButtonElement>("#beforeElement")
                        ?.focus();
                });
            }
            return index;
        }, player);
        expect(aboutIndex).to.be.greaterThan(-1);
        for (let i = 0; i < aboutIndex; i++) {
            await browser.keys("ArrowDown");
        }
        await browser.keys("Enter");

        const focusAfterItemAction = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            return {
                menuHidden: shadow
                    .querySelector("#context-menu-overlay")!
                    .classList.contains("hidden"),
                movieFocused:
                    shadow.activeElement === shadow.querySelector("#container"),
                playerFocused: document.activeElement === element,
            };
        }, player);
        expect(focusAfterItemAction).to.deep.equal({
            menuHidden: true,
            movieFocused: true,
            playerFocused: true,
        });

        await browser.keys([Key.Shift, Key.F10]);
        const menuReopenedAfterActivation = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const items = Array.from(
                shadow.querySelectorAll<HTMLButtonElement>(
                    "#context-menu .menu-item:not(:disabled)",
                ),
            );
            return {
                visible: !shadow
                    .querySelector("#context-menu-overlay")!
                    .classList.contains("hidden"),
                firstItemFocused: items[0] === shadow.activeElement,
            };
        }, player);
        expect(menuReopenedAfterActivation).to.deep.equal({
            visible: true,
            firstItemFocused: true,
        });

        const f10ForwardedAfterActivation = await browser.execute(() => {
            const testWindow = window as Window & {
                sawF10AtWindow?: boolean;
                onF10Keydown?: (event: KeyboardEvent) => void;
                originalWindowOpen?: typeof window.open;
            };
            if (testWindow.onF10Keydown) {
                window.removeEventListener("keydown", testWindow.onF10Keydown);
            }
            if (testWindow.originalWindowOpen) {
                window.open = testWindow.originalWindowOpen;
            }
            const sawF10 = testWindow.sawF10AtWindow ?? false;
            delete testWindow.onF10Keydown;
            delete testWindow.sawF10AtWindow;
            delete testWindow.originalWindowOpen;
            return sawF10;
        });
        expect(f10ForwardedAfterActivation).to.equal(false);
        await browser.keys("Escape");
    });

    it("preserves focus when toggling volume mute with the keyboard", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);

        await browser.keys([Key.Shift, Key.F10]);
        const volumeIndex = await browser.execute((element) => {
            const items = Array.from(
                element.shadowRoot!.querySelectorAll<HTMLButtonElement>(
                    "#context-menu .menu-item:not(:disabled)",
                ),
            );
            return items.findIndex((item) =>
                item.textContent?.toLowerCase().includes("volume"),
            );
        }, player);
        expect(volumeIndex).to.be.greaterThan(-1);
        for (let i = 0; i < volumeIndex; i++) {
            await browser.keys("ArrowDown");
        }
        await browser.keys("Enter");

        const volumeControlFocused = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector(
                "#volume-controls-modal",
            ) as HTMLElement;
            const active = shadow.activeElement as HTMLElement | null;
            return (
                !modal.classList.contains("hidden") &&
                !!active &&
                modal.contains(active)
            );
        }, player);
        expect(volumeControlFocused).to.equal(true);
        const volumeSliderLabel = await browser.execute((element) => {
            return element.shadowRoot
                ?.querySelector("#volume-slider")
                ?.getAttribute("aria-label");
        }, player);
        expect(volumeSliderLabel).to.equal("Volume");
        await browser.keys("Enter");

        const muted = await browser.execute((element) => {
            return (
                element.shadowRoot?.querySelector<HTMLInputElement>(
                    "#volume-slider",
                )?.disabled ?? false
            );
        }, player);
        expect(muted).to.equal(true);
        const muteButtonHasFocus = await browser.execute((element) => {
            return element.shadowRoot?.activeElement?.id === "volume-mute";
        }, player);
        expect(muteButtonHasFocus).to.equal(true);

        await browser.keys("Enter");

        const unmuted = await browser.execute((element) => {
            return (
                element.shadowRoot?.querySelector<HTMLInputElement>(
                    "#volume-slider",
                )?.disabled === false
            );
        }, player);
        expect(unmuted).to.equal(true);
        const unmuteButtonHasFocus = await browser.execute((element) => {
            return element.shadowRoot?.activeElement?.id === "volume-max";
        }, player);
        expect(unmuteButtonHasFocus).to.equal(true);
    });

    it("keeps dialog focus traps scoped to each player", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const firstPlayer = await browser.$("#player").getElement();
        await waitForPlayerToLoad(browser, firstPlayer);

        const focusResults = await browser.execute(async (firstElement) => {
            const ruffle = (window.RufflePlayer as Setup.PublicAPI).newest()!;
            const secondPlayer = ruffle.createPlayer();
            secondPlayer.id = "secondPlayer";
            secondPlayer.style.display = "block";
            secondPlayer.style.marginTop = "24px";
            document.body.appendChild(secondPlayer);
            await (secondPlayer as Player.PlayerElement)
                .ruffle()
                .load(
                    new URL(
                        "tab_ordering_custom_basic.swf",
                        window.location.href,
                    ).href,
                );

            const firstShadow = firstElement.shadowRoot!;
            const secondShadow = secondPlayer.shadowRoot!;
            // Use each player's topmost modal, matching the modal stack used
            // by its focus trap.
            const firstModal = Array.from(
                firstShadow.querySelectorAll<HTMLDivElement>(".modal"),
            ).at(-1)!;
            const secondModal = Array.from(
                secondShadow.querySelectorAll<HTMLDivElement>(".modal"),
            ).at(-1)!;
            firstModal.classList.remove("hidden");

            // The movie containers are not normally focusable, so add
            // programmatic-only tab stops to exercise each player's trap.
            const firstContainer =
                firstShadow.querySelector<HTMLElement>("#container")!;
            firstContainer.tabIndex = -1;
            const secondContainer =
                secondShadow.querySelector<HTMLElement>("#container")!;
            secondContainer.tabIndex = -1;

            // Focus on the second player's host must remain independent of
            // the first player's dialog, even while that dialog is open.
            secondPlayer.focus();
            const secondPlayerRetainedIndependentFocus =
                document.activeElement === secondPlayer;

            // Focus a native control elsewhere in the first player's shadow tree.
            // The play button is normally hidden, so expose it for this assertion.
            const firstPlayButton =
                firstShadow.querySelector<HTMLButtonElement>("#play-button")!;
            firstPlayButton.style.display = "block";
            firstPlayButton.focus();
            const firstDialogRetainedFocus = firstModal.contains(
                firstShadow.activeElement,
            );

            // With both dialogs open, focusing the second player's controls
            // must remain independent of the first player's focus trap.
            secondModal.classList.remove("hidden");
            const secondClose = secondModal.querySelector(
                ".close-modal",
            ) as HTMLButtonElement;
            secondClose.focus();
            const secondDialogReceivedFocus =
                secondShadow.activeElement === secondClose;

            // The second player's own trap redirects focus within its dialog.
            secondContainer.focus();
            const secondDialogRetainedFocus = secondModal.contains(
                secondShadow.activeElement,
            );

            return {
                secondPlayerRetainedIndependentFocus,
                firstDialogRetainedFocus,
                secondDialogReceivedFocus,
                secondDialogRetainedFocus,
            };
        }, firstPlayer);

        expect(focusResults).to.deep.equal({
            secondPlayerRetainedIndependentFocus: true,
            firstDialogRetainedFocus: true,
            secondDialogReceivedFocus: true,
            secondDialogRetainedFocus: true,
        });
    });

    it("traps focus in native dialogs and restores it on close", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);

        // Move away from the first SWF tab stop so a reset to the beginning
        // is distinguishable from preserving the current selection.
        await clearTraceOutput(browser, player);
        await browser.keys("Tab");
        await expectTraceOutput(browser, player, [
            "Tab pressed",
            "Focus changed",
            "  old: _level0.text1",
            "  new: _level0.text3",
        ]);
        await clearTraceOutput(browser, player);

        await browser.keys([Key.Shift, Key.F10]);
        const volumeIndex = await browser.execute((element) => {
            const items = Array.from(
                element.shadowRoot!.querySelectorAll<HTMLButtonElement>(
                    "#context-menu .menu-item:not(:disabled)",
                ),
            );
            return items.findIndex((item) =>
                item.textContent?.toLowerCase().includes("volume"),
            );
        }, player);
        expect(volumeIndex).to.be.greaterThan(-1);
        for (let i = 0; i < volumeIndex; i++) {
            await browser.keys("ArrowDown");
        }
        await browser.keys("Enter");

        const dialog = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector(
                "#volume-controls-modal",
            ) as HTMLElement;
            const activeElement = shadow.activeElement as HTMLElement | null;
            return {
                role: modal.getAttribute("role"),
                ariaModal: modal.hasAttribute("aria-modal"),
                label: modal.getAttribute("aria-label"),
                focusInside: !!activeElement && modal.contains(activeElement),
            };
        }, player);
        expect(dialog).to.deep.equal({
            role: "dialog",
            ariaModal: false,
            label: "Volume controls",
            focusInside: true,
        });

        const controls = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector(
                "#volume-controls-modal",
            ) as HTMLElement;
            const focusable = Array.from(
                modal.querySelectorAll<HTMLElement>(
                    'a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])',
                ),
            ).filter(
                (control) =>
                    control.getClientRects().length > 0 &&
                    getComputedStyle(control).visibility !== "hidden",
            );
            focusable[0]?.focus();
            return {
                first: focusable[0]?.id ?? focusable[0]?.className,
            };
        }, player);
        expect(controls.first).to.equal("volume-max");

        await browser.keys([Key.Shift, Key.Tab]);
        const reverseTabWrapped = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector(
                "#volume-controls-modal",
            ) as HTMLElement;
            return shadow.activeElement === modal.querySelector(".close-modal");
        }, player);
        expect(reverseTabWrapped).to.equal(true);

        await browser.keys("Tab");
        const forwardTabWrapped = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector(
                "#volume-controls-modal",
            ) as HTMLElement;
            return shadow.activeElement === modal.querySelector("#volume-max");
        }, player);
        expect(forwardTabWrapped).to.equal(true);

        // Programmatic focus elsewhere inside this player is redirected back
        // into its dialog. Focus in another player or on the page is independent.
        await browser.execute((element) => {
            element
                .shadowRoot!.querySelector<HTMLElement>("#container")!
                .focus();
        }, player);
        await browser.waitUntil(
            async () =>
                await browser.execute((element) => {
                    const shadow = element.shadowRoot!;
                    const modal = shadow.querySelector(
                        "#volume-controls-modal",
                    ) as HTMLElement;
                    const activeElement =
                        shadow.activeElement as HTMLElement | null;
                    return !!activeElement && modal.contains(activeElement);
                }, player),
            {
                timeoutMsg:
                    "Expected programmatic focus outside the dialog to be redirected inside",
            },
        );

        await browser.keys("Escape");
        const focusRestored = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const modal = shadow.querySelector(
                "#volume-controls-modal",
            ) as HTMLElement;
            return (
                modal.classList.contains("hidden") &&
                shadow.activeElement === shadow.querySelector("#container")
            );
        }, player);
        expect(focusRestored).to.equal(true);

        // The modal's focus trap must not reset the underlying SWF selection.
        await clearTraceOutput(browser, player);
        await browser.keys("Tab");
        await expectTraceOutput(browser, player, [
            "Tab pressed",
            "Focus changed",
            "  old: _level0.text3",
            "  new: _level0.text2",
        ]);
    });

    it("exposes the play and unmute overlays as keyboard-accessible buttons", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);

        const labels = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const playButton = shadow.querySelector(
                "#play-button",
            ) as HTMLButtonElement;
            const unmuteButton = shadow.querySelector(
                "#unmute-overlay",
            ) as HTMLButtonElement;
            return {
                playTag: playButton.tagName,
                playLabel: playButton.getAttribute("aria-label"),
                unmuteTag: unmuteButton.tagName,
                unmuteLabel: unmuteButton.getAttribute("aria-label"),
            };
        }, player);
        expect(labels).to.deep.equal({
            playTag: "BUTTON",
            playLabel: "Play",
            unmuteTag: "BUTTON",
            unmuteLabel: "Click to unmute",
        });

        // A visible native overlay must participate in sequential Tab
        // navigation even when the SWF has its own focusable objects.
        await clearTraceOutput(browser, player);
        await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const button = shadow.querySelector(
                "#play-button",
            ) as HTMLButtonElement;
            button.style.display = "block";
            shadow.querySelector<HTMLElement>("#container")!.focus();
        }, player);
        await browser.keys("Tab");
        const playButtonHasFocus = await browser.execute((element) => {
            return (
                element.shadowRoot?.activeElement ===
                element.shadowRoot?.querySelector("#play-button")
            );
        }, player);
        expect(playButtonHasFocus).to.equal(true);
        await assertNoMoreTraceOutput(browser, player);

        // Reverse Tab from the overlay returns to the movie instead of
        // leaving the player, without changing the SWF's focused object.
        await browser.keys([Key.Shift, Key.Tab]);
        const movieHasFocusAfterReverseTab = await browser.execute(
            (element) => {
                const shadow = element.shadowRoot!;
                const container = shadow.querySelector("#container")!;
                return shadow.activeElement === container;
            },
            player,
        );
        expect(movieHasFocusAfterReverseTab).to.equal(true);
        await assertNoMoreTraceOutput(browser, player);

        // Forward Tab can return to the still-visible overlay.
        await browser.keys("Tab");
        const playButtonHasFocusAgain = await browser.execute((element) => {
            return (
                element.shadowRoot?.activeElement ===
                element.shadowRoot?.querySelector("#play-button")
            );
        }, player);
        expect(playButtonHasFocusAgain).to.equal(true);

        // Native keyboard activation returns focus to the movie.
        await browser.keys("Enter");
        await browser.waitUntil(
            async () =>
                await browser.execute((element) => {
                    return (
                        (
                            element.shadowRoot!.querySelector(
                                "#play-button",
                            ) as HTMLElement
                        ).style.display === "none"
                    );
                }, player),
            { timeoutMsg: "Expected Enter to activate the play button" },
        );
        const movieHasFocusAfterPlay = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            return shadow.activeElement === shadow.querySelector("#container");
        }, player);
        expect(movieHasFocusAfterPlay).to.equal(true);

        await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            const button = shadow.querySelector(
                "#unmute-overlay",
            ) as HTMLButtonElement;
            button.style.display = "block";
            shadow.querySelector<HTMLElement>("#container")!.focus();
        }, player);
        await browser.keys("Tab");
        const unmuteButtonHasFocus = await browser.execute((element) => {
            return (
                element.shadowRoot?.activeElement ===
                element.shadowRoot?.querySelector("#unmute-overlay")
            );
        }, player);
        expect(unmuteButtonHasFocus).to.equal(true);
        await assertNoMoreTraceOutput(browser, player);

        // Reverse Tab from the unmute overlay returns to the movie and
        // preserves the existing SWF selection.
        await browser.keys([Key.Shift, Key.Tab]);
        const movieHasFocusAfterUnmuteReverseTab = await browser.execute(
            (element) => {
                const shadow = element.shadowRoot!;
                const container = shadow.querySelector("#container")!;
                return shadow.activeElement === container;
            },
            player,
        );
        expect(movieHasFocusAfterUnmuteReverseTab).to.equal(true);
        await assertNoMoreTraceOutput(browser, player);

        await browser.keys("Tab");
        const unmuteButtonHasFocusAgain = await browser.execute((element) => {
            return (
                element.shadowRoot?.activeElement ===
                element.shadowRoot?.querySelector("#unmute-overlay")
            );
        }, player);
        expect(unmuteButtonHasFocusAgain).to.equal(true);

        await browser.keys("Enter");
        await browser.waitUntil(
            async () =>
                await browser.execute((element) => {
                    return (
                        (
                            element.shadowRoot!.querySelector(
                                "#unmute-overlay",
                            ) as HTMLElement
                        ).style.display === "none"
                    );
                }, player),
            { timeoutMsg: "Expected Enter to activate the unmute button" },
        );
        const movieHasFocusAfterUnmute = await browser.execute((element) => {
            const shadow = element.shadowRoot!;
            return shadow.activeElement === shadow.querySelector("#container");
        }, player);
        expect(movieHasFocusAfterUnmute).to.equal(true);

        // Once the overlays are hidden, ordinary SWF Tab ordering resumes.
        await clearTraceOutput(browser, player);
        await browser.keys("Tab");
        await expectTraceOutput(browser, player, [
            "Tab pressed",
            "Focus changed",
            "  old: _level0.text1",
            "  new: _level0.text3",
        ]);
    });

    it("does not yield reverse Tab when the page cancels it", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);

        await browser.execute(() => {
            const testWindow = window as Window & {
                cancelReverseTab?: (event: KeyboardEvent) => void;
            };
            testWindow.cancelReverseTab = (event) => {
                if (event.key === "Tab" && event.shiftKey) {
                    event.preventDefault();
                }
            };
            document.addEventListener(
                "keydown",
                testWindow.cancelReverseTab,
                true,
            );
        });

        try {
            // Move from the initial selection to the first SWF tab stop, then
            // cancel reverse traversal at the page level. The movie must retain
            // its focused shadow descendant instead of yielding focus to the host.
            await focusElement(player);
            await browser.keys("Tab");
            await browser.keys([Key.Shift, Key.Tab]);

            const movieStillFocused = await browser.execute((element) => {
                const shadow = element.shadowRoot;
                const container = shadow?.querySelector("#container");
                const activeElement = shadow?.activeElement;
                return (
                    !!container &&
                    !!activeElement &&
                    (activeElement === container ||
                        container.contains(activeElement))
                );
            }, player);
            expect(movieStillFocused).to.equal(true);

            // The same cancellation must preserve focus on the first native
            // control, rather than moving focus to the host prematurely.
            const closeButtonFocused = await browser.execute((element) => {
                const shadow = element.shadowRoot!;
                const modal = shadow.querySelector(
                    "#hardware-acceleration-modal",
                ) as HTMLElement;
                modal.classList.remove("hidden");
                const closeButton = modal.querySelector(
                    ".close-modal",
                ) as HTMLButtonElement;
                closeButton.focus();
                return shadow.activeElement === closeButton;
            }, player);
            expect(closeButtonFocused).to.equal(true);

            await browser.keys([Key.Shift, Key.Tab]);
            const modalControlStillFocused = await browser.execute(
                (element) => {
                    const shadow = element.shadowRoot!;
                    return (
                        shadow.activeElement ===
                        shadow.querySelector(
                            "#hardware-acceleration-modal .close-modal",
                        )
                    );
                },
                player,
            );
            expect(modalControlStillFocused).to.equal(true);
        } finally {
            await browser.execute(() => {
                const testWindow = window as Window & {
                    cancelReverseTab?: (event: KeyboardEvent) => void;
                };
                if (testWindow.cancelReverseTab) {
                    document.removeEventListener(
                        "keydown",
                        testWindow.cancelReverseTab,
                        true,
                    );
                    delete testWindow.cancelReverseTab;
                }
            });
        }
    });
    it("restores movie focus when a later window listener cancels reverse Tab", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);
        await clearTraceOutput(browser, player);

        const before = await browser.$("#beforeElement").getElement();
        await focusElement(before);
        await browser.keys("Tab");
        expect(await isActiveElement(player)).to.equal(true);

        const movieContainerFocused = await browser.execute((element) => {
            const shadow = element.shadowRoot;
            return (
                !!shadow &&
                shadow.activeElement === shadow.querySelector("#container")
            );
        }, player);
        expect(movieContainerFocused).to.equal(true);

        // Move the SWF focus from its initial selection to the first tab stop.
        await browser.keys("Tab");
        await clearTraceOutput(browser, player);

        await browser.execute(() => {
            const testWindow = window as Window & {
                cancelReverseTab?: (event: KeyboardEvent) => void;
            };
            testWindow.cancelReverseTab = (event) => {
                if (event.key === "Tab" && event.shiftKey) {
                    event.preventDefault();
                }
            };
            // Ruffle's window listener was registered during initialization.
            // This later bubble listener runs after Ruffle has prepared the exit.
            window.addEventListener("keydown", testWindow.cancelReverseTab);
        });

        try {
            await browser.keys([Key.Shift, Key.Tab]);

            await browser.waitUntil(
                async () =>
                    await browser.execute((element) => {
                        const shadow = element.shadowRoot;
                        const container = shadow?.querySelector("#container");
                        const activeElement = shadow?.activeElement;
                        return (
                            !!container &&
                            !!activeElement &&
                            (container === activeElement ||
                                container.contains(activeElement))
                        );
                    }, player),
                {
                    timeoutMsg:
                        "Expected cancelled reverse Tab to restore movie focus",
                },
            );

            // FocusTracker should retain the selected SWF object across the
            // cancelled handoff, not restart at the first tab stop.
            await clearTraceOutput(browser, player);
            await browser.keys("Tab");
            await expectTraceOutput(browser, player, [
                "Tab pressed",
                "Focus changed",
                "  old: _level0.text3",
                "  new: _level0.text2",
            ]);

            const nativeControlHasFocus = await browser.execute((element) => {
                const shadow = element.shadowRoot!;
                const modal = shadow.querySelector(
                    "#hardware-acceleration-modal",
                ) as HTMLElement;
                modal.classList.remove("hidden");
                const closeButton = modal.querySelector(
                    ".close-modal",
                ) as HTMLButtonElement;
                closeButton.focus();
                return shadow.activeElement === closeButton;
            }, player);
            expect(nativeControlHasFocus).to.equal(true);

            await browser.keys([Key.Shift, Key.Tab]);
            await browser.waitUntil(
                async () =>
                    await browser.execute((element) => {
                        const shadow = element.shadowRoot!;
                        return (
                            shadow.activeElement ===
                            shadow.querySelector(
                                "#hardware-acceleration-modal a[href]",
                            )
                        );
                    }, player),
                {
                    timeoutMsg:
                        "Expected cancelled reverse Tab to restore native control focus",
                },
            );
        } finally {
            await browser.execute(() => {
                const testWindow = window as Window & {
                    cancelReverseTab?: (event: KeyboardEvent) => void;
                };
                if (testWindow.cancelReverseTab) {
                    window.removeEventListener(
                        "keydown",
                        testWindow.cancelReverseTab,
                    );
                    delete testWindow.cancelReverseTab;
                }
            });
        }
    });
    it("preserves page focus when it cancels reverse Tab", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await focusElement(player);
        await playAndMonitor(browser, player, [
            "Focus changed",
            "  old: null",
            "  new: _level0.text1",
        ]);
        await clearTraceOutput(browser, player);

        const before = await browser.$("#beforeElement").getElement();
        await focusElement(before);
        await browser.keys("Tab");
        expect(await isActiveElement(player)).to.equal(true);
        await browser.keys("Tab");

        await browser.execute(() => {
            const testWindow = window as Window & {
                cancelReverseTab?: (event: KeyboardEvent) => void;
            };
            testWindow.cancelReverseTab = (event) => {
                if (event.key === "Tab" && event.shiftKey) {
                    event.preventDefault();
                    document.getElementById("beforeElement")?.focus();
                }
            };
            // This later listener runs after Ruffle has prepared the handoff.
            window.addEventListener("keydown", testWindow.cancelReverseTab);
        });

        try {
            await browser.keys([Key.Shift, Key.Tab]);
            // Let the deferred handoff recovery run before asserting focus.
            await browser.pause(50);
            expect(await isActiveElement(before)).to.equal(true);
        } finally {
            await browser.execute(() => {
                const testWindow = window as Window & {
                    cancelReverseTab?: (event: KeyboardEvent) => void;
                };
                if (testWindow.cancelReverseTab) {
                    window.removeEventListener(
                        "keydown",
                        testWindow.cancelReverseTab,
                    );
                    delete testWindow.cancelReverseTab;
                }
            });
        }
    });
    it("restores modal focus to a sibling in an enclosing shadow root", async function () {
        await openTest(
            browser,
            "integration_tests/tab_focus_navigation",
            "index_nested_shadow.html",
        );
        await injectRuffleAndWait(browser);

        const result = await browser.execute(async () => {
            const host = document.getElementById("shadowHost")!;
            const outerRoot = host.attachShadow({ mode: "open" });
            const sibling = document.createElement("button");
            sibling.id = "outerShadowSibling";
            sibling.textContent = "Sibling control";

            const ruffle = (window.RufflePlayer as Setup.PublicAPI).newest()!;
            const player = ruffle.createPlayer();
            player.id = "player";
            outerRoot.append(sibling, player);
            await (player as Player.PlayerElement)
                .ruffle()
                .load(
                    new URL(
                        "tab_ordering_custom_basic.swf",
                        window.location.href,
                    ).href,
                );

            sibling.focus();
            player.shadowRoot!.querySelector("#container")!.dispatchEvent(
                new MouseEvent("mouseover", {
                    bubbles: true,
                    composed: true,
                }),
            );

            const modal = player.shadowRoot!.querySelector(
                "#hardware-acceleration-modal",
            )!;
            return {
                warningVisible: !modal.classList.contains("hidden"),
                siblingRetainedFocus: outerRoot.activeElement === sibling,
            };
        });
        // Only CPU renderers install this warning.
        if (!result.warningVisible) {
            this.skip();
        }
        expect(result.siblingRetainedFocus).to.equal(true);

        const player = await (
            await browser.$("#shadowHost").shadow$("#player")
        ).getElement();
        const focusRestored = await browser.execute((element) => {
            const outerRoot = element.getRootNode() as ShadowRoot;
            const sibling = outerRoot.querySelector(
                "#outerShadowSibling",
            ) as HTMLButtonElement;
            const closeButton = element.shadowRoot!.querySelector(
                "#hardware-acceleration-modal .close-modal",
            ) as HTMLButtonElement;

            // Simulate the user focusing and activating the close control.
            closeButton.focus();
            closeButton.click();
            return (
                element
                    .shadowRoot!.querySelector("#hardware-acceleration-modal")!
                    .classList.contains("hidden") &&
                outerRoot.activeElement === sibling
            );
        }, player);
        expect(focusRestored).to.equal(true);
    });

    it("reattaches context-menu shortcuts when the player reconnects", async () => {
        await openTest(browser, "integration_tests/tab_focus_navigation");
        await injectRuffleAndWait(browser);

        const player = await browser.$("#player").getElement();
        await waitForPlayerToLoad(browser, player);

        // Disconnecting destroys the running movie and removes document-level
        // listeners. Reconnecting must restore the keyboard context-menu hook.
        await browser.execute((element) => {
            const parent = element.parentElement!;
            element.remove();
            parent.appendChild(element);
        }, player);

        await focusElement(player);
        await browser.keys([Key.Shift, Key.F10]);
        await browser.waitUntil(
            async () =>
                await browser.execute((element) => {
                    return !element
                        .shadowRoot!.querySelector("#context-menu-overlay")!
                        .classList.contains("hidden");
                }, player),
            {
                timeoutMsg:
                    "Expected the context menu shortcut after reconnect",
            },
        );
        const menuVisible = await browser.execute((element) => {
            return !element
                .shadowRoot!.querySelector("#context-menu-overlay")!
                .classList.contains("hidden");
        }, player);
        expect(menuVisible).to.equal(true);
        await browser.keys("Escape");
    });
});
