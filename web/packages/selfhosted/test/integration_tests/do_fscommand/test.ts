import { injectRuffleAndWait, openTest, playAndMonitor } from "../../utils.js";
import { expect } from "chai";

declare global {
    interface Window {
        fsCommands: [string, string, string][];
    }
}

async function playAndGetFSCommands(selector: string) {
    const player = await browser.$(selector).getElement();
    await playAndMonitor(browser, player, ["Loaded!", "Done!"]);

    return await browser.execute(() => {
        const calls = window.fsCommands;
        window.fsCommands = [];
        return calls;
    });
}

function expectedCalls(target: string) {
    return [
        [target, "throw", ""],
        [target, "command", "some args"],
        [target, "no_args", ""],
    ];
}

// Checks which `<name>_DoFSCommand(command, args)` function is called for
// embeds and objects with a name and an id, with only a name and with only
// an id, for an object with a nested embed of the same name, and for an
// embed without script access. The page's handlers throw on "throw".
describe("DoFSCommand", () => {
    it("loads the test", async () => {
        await openTest(browser, "integration_tests/do_fscommand");
        await injectRuffleAndWait(browser);
    });

    it("calls <name>_DoFSCommand for an embed", async () => {
        expect(await playAndGetFSCommands("#embed_id")).to.deep.equal(
            expectedCalls("embed_name"),
        );
    });

    it("calls <name>_DoFSCommand for an object with an id", async () => {
        expect(await playAndGetFSCommands("#object_id")).to.deep.equal(
            expectedCalls("object_name"),
        );
    });

    it("calls <name>_DoFSCommand for an object without an id", async () => {
        expect(
            await playAndGetFSCommands("[name='object_without_id']"),
        ).to.deep.equal(expectedCalls("object_without_id"));
    });

    it("calls <name>_DoFSCommand once for an object with a nested embed", async () => {
        expect(
            await playAndGetFSCommands("#nested_container ruffle-embed"),
        ).to.deep.equal(expectedCalls("nested"));
    });

    it("calls <id>_DoFSCommand for an embed without a name", async () => {
        expect(await playAndGetFSCommands("#embed_without_name")).to.deep.equal(
            expectedCalls("embed_without_name"),
        );
    });

    it("calls <id>_DoFSCommand for an object without a name", async () => {
        expect(
            await playAndGetFSCommands("#object_without_name"),
        ).to.deep.equal(expectedCalls("object_without_name"));
    });

    it("doesn't call <name>_DoFSCommand without script access", async () => {
        expect(await playAndGetFSCommands("#no_script_access")).to.deep.equal(
            [],
        );
    });
});
