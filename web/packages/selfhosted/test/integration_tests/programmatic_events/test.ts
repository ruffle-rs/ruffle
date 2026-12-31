import {
    assertNoMoreTraceOutput,
    clearTraceOutput,
    expectTraceOutput,
    injectRuffleAndWait,
    openTest,
    playAndMonitor,
} from "../../utils.js";
import { expect, use } from "chai";
import chaiHtml from "chai-html";

use(chaiHtml);

async function focusElement(element: WebdriverIO.Element) {
    await browser.execute((el) => {
        el.focus();
    }, element);
}

async function typeText(text: string) {
    for (let i = 0; i < text.length; i++) {
        await browser.keys(`${text.charAt(i)}`);
    }
}

// The idea of the test is to verify whether the site
// can programmatically send events to Ruffle.
// This is used by websites e.g. for implementing custom
// input overlays for mobile.
describe("Programmatic Events", () => {
    it("load the test", async () => {
        await openTest(browser, "integration_tests/programmatic_events");
        await injectRuffleAndWait(browser);
        const player = await browser.$("<ruffle-object>").getElement();
        await playAndMonitor(browser, player, ["Loaded!"]);
    });

    it("lets browser tab navigation enter and leave the player", async () => {
        const before = await browser.$("#beforeElement").getElement();
        const player = await browser.$("#objectElement").getElement();
        const after = await browser.$("#inputElement").getElement();

        await clearTraceOutput(browser, player);
        await focusElement(before);
        await browser.keys("Tab");

        const playerHasFocus = await browser.execute(
            (element) => document.activeElement === element,
            player,
        );
        expect(playerHasFocus).to.equal(true);

        await browser.keys("Tab");

        const afterHasFocus = await browser.execute(
            (element) => document.activeElement === element,
            after,
        );
        expect(afterHasFocus).to.equal(true);
        await clearTraceOutput(browser, player);
    });

    it("lets keyboard users reach and activate native modal controls", async () => {
        const before = await browser.$("#beforeElement").getElement();
        const player = await browser.$("#objectElement").getElement();

        await browser.execute((element) => {
            const modal = element.shadowRoot!.querySelector(
                "#hardware-acceleration-modal",
            ) as HTMLElement;
            modal.classList.remove("hidden");
        }, player);

        await clearTraceOutput(browser, player);
        await focusElement(before);

        let closeButtonHasFocus = false;
        for (let i = 0; i < 4 && !closeButtonHasFocus; i++) {
            await browser.keys("Tab");
            closeButtonHasFocus = await browser.execute((element) => {
                const activeElement = element.shadowRoot?.activeElement;
                return (
                    activeElement instanceof HTMLButtonElement &&
                    activeElement.matches(
                        "#hardware-acceleration-modal .close-modal",
                    )
                );
            }, player);
        }
        expect(closeButtonHasFocus).to.equal(true);

        // Tab navigation may have sent the final Tab keydown to the SWF before
        // focus moved to the native close button. The assertion below concerns
        // only the Enter activation and its keyup.
        await clearTraceOutput(browser, player);
        await browser.keys("Enter");

        const modalIsHidden = await browser.execute((element) => {
            const modal = element.shadowRoot?.querySelector(
                "#hardware-acceleration-modal",
            );
            return modal?.classList.contains("hidden") ?? false;
        }, player);
        expect(modalIsHidden).to.equal(true);

        // Enter was handled by the native button, not the SWF. Its activation
        // returns focus to the movie before keyup, which must not be forwarded.
        await assertNoMoreTraceOutput(browser, player);
        await clearTraceOutput(browser, player);
    });

    // See https://github.com/ruffle-rs/ruffle/issues/6952#issuecomment-1133990189
    it("scenario: programmatic pointerdown on the player", async () => {
        const player = await browser.$("#objectElement").getElement();

        await focusElement(await browser.$("#inputElement").getElement());

        await typeText("should be ignored");

        await browser.execute((el) => {
            el.dispatchEvent(new PointerEvent("pointerdown"));
        }, player);

        await browser.execute((el) => {
            el.dispatchEvent(
                new KeyboardEvent("keydown", {
                    key: "ArrowRight",
                    code: "ArrowRight",
                    keyCode: 39,
                    bubbles: true,
                }),
            );
        }, player);

        await expectTraceOutput(browser, player, ["onKeyDown(0,39)"]);

        await browser.keys("x");

        await expectTraceOutput(browser, player, [
            "onKeyDown(120,88)",
            "onKeyUp(120,88)",
        ]);
    });

    // That has been possible since https://github.com/ruffle-rs/ruffle/pull/17158,
    // so ideally we want to preserve this behavior.
    it("scenario: programmatic focus on the container", async () => {
        const player = await browser.$("#objectElement").getElement();

        await focusElement(await browser.$("#inputElement").getElement());

        await typeText("should be ignored");

        await focusElement(await player.shadow$("#container").getElement());

        await browser.execute((el) => {
            el.dispatchEvent(
                new KeyboardEvent("keydown", {
                    key: "ArrowRight",
                    code: "ArrowRight",
                    keyCode: 39,
                    bubbles: true,
                }),
            );
        }, player);

        await expectTraceOutput(browser, player, ["onKeyDown(0,39)"]);

        await browser.keys("x");

        await expectTraceOutput(browser, player, [
            "onKeyDown(120,88)",
            "onKeyUp(120,88)",
        ]);
    });

    // That's probably the most sane way of focusing Ruffle.
    it("scenario: programmatic focus on the player", async () => {
        const player = await browser.$("#objectElement").getElement();

        await focusElement(await browser.$("#inputElement").getElement());

        await typeText("should be ignored");

        await focusElement(player);

        await browser.execute((el) => {
            el.dispatchEvent(
                new KeyboardEvent("keydown", {
                    key: "ArrowRight",
                    code: "ArrowRight",
                    keyCode: 39,
                    bubbles: true,
                }),
            );
        }, player);

        await expectTraceOutput(browser, player, ["onKeyDown(0,39)"]);

        await browser.keys("x");

        await expectTraceOutput(browser, player, [
            "onKeyDown(120,88)",
            "onKeyUp(120,88)",
        ]);
    });

    it("scenario: example input overlay", async () => {
        const player = await browser.$("#objectElement").getElement();
        const overlay = await browser.$("#overlay");

        await focusElement(await browser.$("#inputElement").getElement());

        await typeText("should be ignored");

        await overlay.click();

        await expectTraceOutput(browser, player, ["onKeyDown(0,39)"]);

        await browser.keys("x");

        await expectTraceOutput(browser, player, [
            "onKeyDown(120,88)",
            "onKeyUp(120,88)",
        ]);
    });

    it("no more traces", async function () {
        const player = await browser.$("#objectElement").getElement();
        assertNoMoreTraceOutput(browser, player);
    });
});
