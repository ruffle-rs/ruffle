import { strict as assert } from "assert";
import { JSDOM } from "jsdom";
import { hasOptOut, setIgnoreOptOut } from "../src/opt-out";

describe("hasOptOut", function () {
    afterEach(function () {
        setIgnoreOptOut(false);
    });

    it("should check the element itself", function () {
        const { document } = new JSDOM().window;
        const target = document.createElement("embed");
        target.setAttribute("data-ruffle-optout", "");

        assert.strictEqual(hasOptOut(target), true);
    });

    it("should check ancestors without affecting siblings", function () {
        const { document } = new JSDOM().window;
        const parent = document.createElement("div");
        const optedOut = document.createElement("embed");
        const unaffected = document.createElement("embed");
        parent.setAttribute("data-ruffle-optout", "");
        parent.append(optedOut);
        document.body.append(parent, unaffected);

        assert.strictEqual(hasOptOut(optedOut), true);
        assert.strictEqual(hasOptOut(unaffected), false);
    });

    it("should use the current ancestor state when checking an element", function () {
        const { document } = new JSDOM().window;
        const parent = document.createElement("div");
        const target = document.createElement("embed");
        parent.append(target);
        document.body.append(parent);

        assert.strictEqual(hasOptOut(target), false);
        parent.setAttribute("data-ruffle-optout", "");
        assert.strictEqual(hasOptOut(target), true);
    });

    it("should honor the extension override independently of page config", function () {
        const dom = new JSDOM();
        const parent = dom.window.document.createElement("div");
        const target = dom.window.document.createElement("embed");
        parent.setAttribute("data-ruffle-optout", "");
        parent.append(target);
        dom.window.document.body.append(parent);

        const pageConfig = { ignoreOptout: false };
        Object.defineProperty(dom.window, "RufflePlayer", {
            value: { config: pageConfig },
        });

        setIgnoreOptOut(true);
        assert.strictEqual(hasOptOut(target), false);

        pageConfig.ignoreOptout = true;
        setIgnoreOptOut(false);
        assert.strictEqual(hasOptOut(target), true);
    });
});
