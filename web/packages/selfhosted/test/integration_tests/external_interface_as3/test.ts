import { expect } from "chai";
import {
    injectRuffleAndWait,
    openTest,
    setupAndPlay,
    waitForPlayerToLoad,
} from "../../utils.js";

interface TestData {
    testString: string;
    testNumber: number;
    testBoolean: boolean;
    testNull: null;
    testNested: { label: string };
    testArray: [string, number, boolean];
}

interface TestWindow extends Omit<Window, "RuffleTest"> {
    ruffleExternalInterfaceData: TestData | null;
}

describe("AS3 ExternalInterface object argument", () => {
    it("passes object properties to JavaScript", async () => {
        await openTest(browser, "integration_tests/external_interface_as3");
        await injectRuffleAndWait(browser);

        const player = await browser.$("<ruffle-object>").getElement();
        await waitForPlayerToLoad(browser, player);
        await setupAndPlay(browser, player);
        await browser.waitUntil(
            async () =>
                await browser.execute(
                    () =>
                        (window as unknown as TestWindow)
                            .ruffleExternalInterfaceData !== null,
                ),
        );

        const actualArgs = await browser.execute(
            () => (window as unknown as TestWindow).ruffleExternalInterfaceData,
        );
        expect(actualArgs).to.eql({
            testString: "hello world",
            testNumber: 42,
            testBoolean: true,
            testNull: null,
            testNested: { label: "nested" },
            testArray: ["array", 7, false],
        });
    });
});
