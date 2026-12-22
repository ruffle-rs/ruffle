import { injectRuffleAndWait, openTest, playAndMonitor } from "../../utils.js";
import { expect, use } from "chai";
import chaiHtml from "chai-html";
import fs from "fs";

use(chaiHtml);

declare global {
    interface Window {
        brokenTextDecoder: unknown;
        brokenTextEncoder: unknown;
    }
}

describe("Page with a broken TextDecoder and TextEncoder", () => {
    it("loads the test", async () => {
        await openTest(browser, `polyfill/broken_text_coders`);
    });

    it("polyfills with Ruffle", async () => {
        await injectRuffleAndWait(browser);
        await browser.$("<ruffle-embed />").waitForExist();
        const actual = await browser
            .$("#test-container")
            .getHTML({ includeSelectorTag: false, pierceShadowRoot: false });
        const expected = fs.readFileSync(
            `${import.meta.dirname}/expected.html`,
            "utf8",
        );
        expect(actual).html.to.equal(expected);
    });

    it("plays a movie", async () => {
        await playAndMonitor(
            browser,
            await browser
                .$("#test-container")
                .$("<ruffle-embed />")
                .getElement(),
        );
    });

    it("doesn't modify the page's globals", async () => {
        const unchanged = await browser.execute(
            () =>
                window.TextDecoder === window.brokenTextDecoder &&
                window.TextEncoder === window.brokenTextEncoder,
        );
        expect(unchanged).to.equal(true);
    });
});
