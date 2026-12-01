import { expect } from "chai";
import {
    hideHardwareAccelerationModal,
    injectRuffleAndWait,
    openTest,
    playAndMonitor,
} from "../../utils.js";

describe("Scaled Canvas device fonts", () => {
    for (const fixture of ["metrics", "autosize", "render", "spans"]) {
        it(`matches Flash ${fixture}`, async () => {
            await openTest(
                browser,
                "integration_tests/device_fonts_scaling_flash",
            );

            const expected = await browser.execute(async (name) => {
                const fonts = await document.fonts.load(
                    '17px "TestFont"',
                    "ab",
                );
                if (!fonts.some((font) => font.status === "loaded")) {
                    throw new Error("TestFont did not load");
                }
                const response = await fetch(`${name}.output.txt`);
                if (!response.ok) {
                    throw new Error(
                        `Could not load Flash output: ${response.status}`,
                    );
                }
                const object = document.querySelector("object");
                if (!object) {
                    throw new Error("Missing Flash object");
                }
                if (name === "render" || name === "spans") {
                    object.width = "480";
                    object.height = name === "render" ? "420" : "400";
                }
                object.data = `${name}.swf`;
                return (await response.text()).trimEnd().split(/\r?\n/);
            }, fixture);

            await injectRuffleAndWait(browser);
            const player = await browser.$("<ruffle-object>").getElement();
            await playAndMonitor(browser, player, expected);

            const renderer = await browser.execute((element) => {
                const player = element as HTMLElement & {
                    ruffle(): {
                        loadedConfig?: { deviceFontRenderer?: string };
                    };
                };
                return player.ruffle().loadedConfig?.deviceFontRenderer;
            }, player);
            expect(renderer).to.equal("canvas");

            if (fixture === "render") {
                await hideHardwareAccelerationModal(browser, player);
                const canvas = await player.shadow$("canvas").getElement();
                const result = await browser.execute(async (element) => {
                    const canvas = element as HTMLCanvasElement;
                    const gl =
                        canvas.getContext("webgl2") ??
                        canvas.getContext("webgl");
                    if (!gl) {
                        throw new Error("Expected a WebGL framebuffer");
                    }

                    const response = await fetch("render.expected.png");
                    if (!response.ok) {
                        throw new Error(
                            `Could not load Flash image: ${response.status}`,
                        );
                    }
                    const image = await createImageBitmap(
                        await response.blob(),
                    );
                    const reference = new OffscreenCanvas(
                        image.width,
                        image.height,
                    );
                    const ctx = reference.getContext("2d");
                    if (!ctx) {
                        throw new Error("Could not read Flash image pixels");
                    }
                    ctx.drawImage(image, 0, 0);
                    const expected = ctx.getImageData(0, 0, 480, 420).data;
                    image.close();

                    const {
                        drawingBufferWidth: width,
                        drawingBufferHeight: height,
                    } = gl;
                    const pixels = new Uint8Array(width * height * 4);
                    gl.readPixels(
                        0,
                        0,
                        width,
                        height,
                        gl.RGBA,
                        gl.UNSIGNED_BYTE,
                        pixels,
                    );

                    function pixelOffset(
                        x: number,
                        y: number,
                        bottomUp: boolean,
                    ) {
                        const column = Math.floor(((x + 0.5) * width) / 480);
                        const row = Math.floor(((y + 0.5) * height) / 420);
                        const framebufferRow = bottomUp
                            ? height - 1 - row
                            : row;
                        return (framebufferRow * width + column) * 4;
                    }

                    // The white cover leaves ink in just one horizontal band.
                    const topDown =
                        (pixels[pixelOffset(261, 154, false)] ?? 255) < 128;
                    const bottomUp =
                        (pixels[pixelOffset(261, 154, true)] ?? 255) < 128;
                    if (topDown === bottomUp) {
                        throw new Error(
                            "Could not locate the visible glyph band",
                        );
                    }

                    let outliers = 0;
                    let maxDifference = 0;
                    for (let glyph = 0; glyph < 6; glyph++) {
                        const left = 256 + 28 * glyph;
                        for (let y = 152; y < 158; y++) {
                            for (let x = left; x < left + 7; x++) {
                                const actual = pixelOffset(x, y, bottomUp);
                                const flash = (y * 480 + x) * 4;
                                for (let channel = 0; channel < 3; channel++) {
                                    const difference = Math.abs(
                                        (pixels[actual + channel] ?? 255) -
                                            (expected[flash + channel] ?? 255),
                                    );
                                    maxDifference = Math.max(
                                        maxDifference,
                                        difference,
                                    );
                                    if (difference > 96) {
                                        outliers++;
                                    }
                                }
                            }
                        }
                    }
                    return { outliers, maxDifference };
                }, canvas);
                expect(result.outliers, JSON.stringify(result)).to.equal(0);
            }

            if (fixture === "spans") {
                await hideHardwareAccelerationModal(browser, player);
                const canvas = await player.shadow$("canvas").getElement();
                const rows = await browser.execute(async (element) => {
                    const canvas = element as HTMLCanvasElement;
                    const gl =
                        canvas.getContext("webgl2") ??
                        canvas.getContext("webgl");
                    if (!gl) {
                        throw new Error("Expected a WebGL framebuffer");
                    }

                    const response = await fetch("spans.flash.txt");
                    if (!response.ok) {
                        throw new Error(
                            `Could not load Flash ink spans: ${response.status}`,
                        );
                    }
                    const expected = (await response.text())
                        .trim()
                        .split(/\r?\n/);

                    const {
                        drawingBufferWidth: width,
                        drawingBufferHeight: height,
                    } = gl;
                    const pixels = new Uint8Array(width * height * 4);
                    gl.readPixels(
                        0,
                        0,
                        width,
                        height,
                        gl.RGBA,
                        gl.UNSIGNED_BYTE,
                        pixels,
                    );

                    function isInk(x: number, y: number, bottomUp: boolean) {
                        const column = Math.floor(((x + 0.5) * width) / 480);
                        const row = Math.floor(((y + 0.5) * height) / 400);
                        const offset =
                            ((bottomUp ? height - 1 - row : row) * width +
                                column) *
                            4;
                        return (
                            (pixels[offset] ?? 255) < 128 &&
                            (pixels[offset + 1] ?? 255) < 128 &&
                            (pixels[offset + 2] ?? 255) < 128 &&
                            (pixels[offset + 3] ?? 0) > 127
                        );
                    }

                    const topDown = isInk(25, 20, false);
                    const bottomUp = isInk(25, 20, true);
                    if (topDown === bottomUp) {
                        throw new Error(
                            "Could not locate the first rendered row",
                        );
                    }

                    function span(left: number, top: number) {
                        let first = -1;
                        let last = -1;
                        for (let x = left; x < left + 240; x++) {
                            for (let y = top; y < top + 30; y++) {
                                if (isInk(x, y, bottomUp)) {
                                    if (first === -1) {
                                        first = x;
                                    }
                                    last = x;
                                    break;
                                }
                            }
                        }
                        return first === -1 ? 0 : last - first + 1;
                    }

                    return expected.map((line, row) => {
                        const [scale, directFlash, scaledFlash] = line
                            .split(",")
                            .map(Number);
                        const top = 12 + row * 34;
                        return {
                            scale,
                            directFlash,
                            scaledFlash,
                            directCanvas: span(0, top),
                            scaledCanvas: span(240, top),
                        };
                    });
                }, canvas);

                expect(rows).to.have.lengthOf(11);
                for (const row of rows) {
                    expect(
                        row.directCanvas,
                        `direct ink span at ${row.scale}x`,
                    ).to.be.closeTo(row.directFlash!, 1);
                    expect(
                        row.scaledCanvas,
                        `scaled ink span at ${row.scale}x`,
                    ).to.be.closeTo(row.scaledFlash!, 1);
                }
            }
        });
    }
});
