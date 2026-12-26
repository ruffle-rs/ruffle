/* eslint-disable @typescript-eslint/no-explicit-any */
import {
    injectRuffleAndWait,
    openTest,
    setupAndPlay,
    throwIfError,
    waitForPlayerToLoad,
} from "../../utils.js";
import { expect } from "chai";

const EXPECTED_PRE_CONTEXT_TRACES = [
    "Stage3D constructor exists: true",
    "Stage3D constructor rejected: true",
    "Context3DBlendFactor constants: true",
    "Context3DBufferUsage constants: true",
    "Context3DClearMask constants: true",
    "Context3DCompareMode constants: true",
    "Context3DMipFilter constants: true",
    "Context3DProfile constants: true",
    "Context3DProgramType constants: true",
    "Context3DRenderMode constants: true",
    "Context3DStencilAction constants: true",
    "Context3DTextureFilter constants: true",
    "Context3DTextureFormat constants: true",
    "Context3DTriangleFace constants: true",
    "Context3DVertexBufferFormat constants: true",
    "Context3DWrapMode constants: true",
    "Context3D supportsVideoTexture: false",
    "Stage3D error event fields: true",
    "Stage3D error event count: true",
    "Stage3D visible false: true",
    "Stage3D visible true: true",
    "Stage3D x property: true",
    "Stage3D invalid x rejected: true",
    "Stage3D y property: true",
    "Stage3D invalid y rejected: true",
    "requestContext3DMatchingProfiles type: function",
    "Empty matching profiles rejected: true",
    "Invalid matching profile entry rejected: true",
    "Stage3D matching profiles accepted: true",
];

const EXPECTED_TRACES = [
    ...EXPECTED_PRE_CONTEXT_TRACES,
    "Stage3D context3DCreate event: true",
    "Stage3D onContext3DCreate callback: true",
    "Context3D enableErrorChecking true: true",
    "Context3D enableErrorChecking false: false",
    "Context3D profile: baseline",
    "Context3D back buffer: 100x80",
    "Context3D driverInfo available: true",
    "Context3D max back buffer sufficient: true",
    "Context3D createVideoTexture type: function",
    "Context3D createVideoTexture returns null: true",
    "Context3D rectangle texture upload and binding: true",
    "IndexBuffer3D ByteArray upload completed",
    "IndexBuffer3D dispose vector upload rejected: true",
    "IndexBuffer3D dispose byte array upload rejected: true",
    "IndexBuffer3D dispose draw rejected: true",
    "VertexBuffer3D ByteArray upload completed",
    "VertexBuffer3D dispose vector upload rejected: true",
    "VertexBuffer3D dispose byte array upload rejected: true",
    "VertexBuffer3D dispose binding rejected: true",
    "Buffer3D dispose test completed",
    "Program3D dispose selection rejected: true",
    "Program3D dispose upload rejected: true",
    "Program3D dispose test completed",
    "Rectangle texture ByteArray constants: true",
    "Rectangle texture short ByteArray constants rejected: true",
    "Rectangle texture matrix constants: true",
    "Rectangle texture short matrix rejected: true",
    "Rectangle texture out-of-range matrix rejected: true",
    "Rectangle texture draw completed",
    "Stage3D visibility render completed",
    "Readback: deferred overlay=-16776961",
    "Readback: deferred drawn",
    "Readback: deferred overlay later=-16776961",
    "Readback: deferred preserve alpha later=-65281",
    "Readback: deferred done=-16711936",
    "Readback: frame 1 context3D=[object Object]",
    "Readback: frame1 texture draw completed",
    "Readback: frame1 drawn",
    "Readback: frame1 pixel:-16711936",
    "Readback: frame 2 context3D=[object Object]",
    "Readback: frame2 texture draw completed",
    "Readback: frame2 bitmap2 pixel:-16711936",
    "Readback complete",
    "Context3D default dispose clears: true",
    "Context3D old context rejects calls: true",
    "Stage3D context3DCreate event: true",
    "Stage3D onContext3DCreate callback: true",
    "Context3D dispose recreated: true",
    "Context3D recreated back buffer: 100x80",
    "Context3D dispose(false) clears: true",
    "Stage3D removed listener not called: true",
    "Stage3D context3DCreate count: true",
    "Context3D dispose test completed",
    "object",
    "Stage3D vertex and index buffer uploads completed",
    "Stage3D triangle draw completed",
    "Stage3D clear and present completed",
];

const EXPECTED_CANVAS_TRACES = [
    ...EXPECTED_PRE_CONTEXT_TRACES,
    "Stage3D renderer error event: true",
    "Stage3D renderer error completed: true",
];

const expectCloseTo = (
    actual: number[],
    expected: number[],
    tolerance: number,
) => {
    expect(actual).to.have.length(4);
    for (let i = 0; i < 4; i++) {
        expect(actual[i]).to.be.closeTo(expected[i]!, tolerance);
    }
};

async function installStage3dHooks(browser: WebdriverIO.Browser) {
    await browser.execute(() => {
        // Keep the WebGL drawing buffer available for the pixel assertions below.
        const canvasPrototype = HTMLCanvasElement.prototype as any;
        const originalGetContext = canvasPrototype.getContext;
        canvasPrototype.getContext = function (
            this: HTMLCanvasElement,
            contextId: string,
            options?: Record<string, unknown>,
        ) {
            if (contextId === "webgl" || contextId === "webgl2") {
                options = { ...options, preserveDrawingBuffer: true };
            }
            const context = originalGetContext.call(this, contextId, options);
            if ((contextId === "webgl" || contextId === "webgl2") && context) {
                const gl = context as any;
                if (gl.__stage3dUploadHookInstalled) {
                    return context;
                }
                gl.__stage3dUploadHookInstalled = true;
                const originalBufferSubData = gl.bufferSubData.bind(gl);
                gl.bufferSubData = function (
                    target: number,
                    offset: number,
                    data: any,
                ) {
                    if (target === 0x8892 || target === 0x8893) {
                        (window as any).__stage3dBufferUploads.push({
                            target,
                            offset,
                            byteLength: data.byteLength,
                        });
                    }
                    return originalBufferSubData(target, offset, data);
                };
                const originalCompressedTexImage2D =
                    gl.compressedTexImage2D.bind(gl);
                gl.compressedTexImage2D = function (
                    target: number,
                    level: number,
                    internalformat: number,
                    width: number,
                    height: number,
                    border: number,
                    data: Uint8Array,
                ) {
                    if (internalformat === 0x83f3) {
                        (window as any).__stage3dCompressedUploads.push({
                            level,
                            width,
                            height,
                            byteLength: data.byteLength,
                        });
                    }
                    return originalCompressedTexImage2D(
                        target,
                        level,
                        internalformat,
                        width,
                        height,
                        border,
                        data,
                    );
                };
                // wgpu's GL backend may use instanced draws, so wrap both variants.
                const wrapDraw = (name: string) => {
                    if (typeof gl[name] !== "function") {
                        return;
                    }
                    const original = gl[name].bind(gl);
                    gl[name] = function (...args: any[]) {
                        const hasSeparateBindings =
                            typeof gl.READ_FRAMEBUFFER_BINDING === "number" &&
                            typeof gl.DRAW_FRAMEBUFFER_BINDING === "number";
                        const hasPixelPackBuffer =
                            typeof gl.PIXEL_PACK_BUFFER_BINDING === "number" &&
                            typeof gl.PIXEL_PACK_BUFFER === "number";
                        const previousReadFbo = hasSeparateBindings
                            ? gl.getParameter(gl.READ_FRAMEBUFFER_BINDING)
                            : gl.getParameter(gl.FRAMEBUFFER_BINDING);
                        const previousDrawFbo = hasSeparateBindings
                            ? gl.getParameter(gl.DRAW_FRAMEBUFFER_BINDING)
                            : previousReadFbo;
                        const previousPixelPackBuffer = hasPixelPackBuffer
                            ? gl.getParameter(gl.PIXEL_PACK_BUFFER_BINDING)
                            : null;
                        const restoreFramebuffers = () => {
                            if (hasSeparateBindings) {
                                gl.bindFramebuffer(
                                    gl.READ_FRAMEBUFFER,
                                    previousReadFbo,
                                );
                                gl.bindFramebuffer(
                                    gl.DRAW_FRAMEBUFFER,
                                    previousDrawFbo,
                                );
                            } else {
                                gl.bindFramebuffer(
                                    gl.FRAMEBUFFER,
                                    previousDrawFbo,
                                );
                            }
                            if (hasPixelPackBuffer) {
                                gl.bindBuffer(
                                    gl.PIXEL_PACK_BUFFER,
                                    previousPixelPackBuffer,
                                );
                            }
                        };
                        try {
                            original(...args);
                            const mode = args[0];
                            const type = args[2];
                            if (
                                mode === gl.TRIANGLES &&
                                type === gl.UNSIGNED_SHORT
                            ) {
                                const samples = gl.getParameter(gl.SAMPLES);
                                if (samples > 0) {
                                    (window as any).__stage3dDrawPixels.push({
                                        samples,
                                        center: null,
                                        scissor: null,
                                        outside: null,
                                    });
                                    return;
                                }
                                // wgpu may leave a different draw framebuffer
                                // or a PIXEL_PACK_BUFFER bound (from prior
                                // readback). Read from the draw target into JS
                                // memory, then restore all bindings exactly.
                                const targetFbo = hasSeparateBindings
                                    ? gl.getParameter(
                                          gl.DRAW_FRAMEBUFFER_BINDING,
                                      )
                                    : gl.getParameter(gl.FRAMEBUFFER_BINDING);
                                if (hasSeparateBindings) {
                                    gl.bindFramebuffer(
                                        gl.READ_FRAMEBUFFER,
                                        targetFbo,
                                    );
                                }
                                if (
                                    hasPixelPackBuffer &&
                                    previousPixelPackBuffer
                                ) {
                                    gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null);
                                }
                                const centerPixel = new Uint8Array(4);
                                const scissorPixel = new Uint8Array(4);
                                const outsidePixel = new Uint8Array(4);
                                gl.readPixels(
                                    50,
                                    50,
                                    1,
                                    1,
                                    gl.RGBA,
                                    gl.UNSIGNED_BYTE,
                                    centerPixel,
                                );
                                gl.readPixels(
                                    42,
                                    50,
                                    1,
                                    1,
                                    gl.RGBA,
                                    gl.UNSIGNED_BYTE,
                                    scissorPixel,
                                );
                                gl.readPixels(
                                    15,
                                    50,
                                    1,
                                    1,
                                    gl.RGBA,
                                    gl.UNSIGNED_BYTE,
                                    outsidePixel,
                                );
                                (window as any).__stage3dDrawPixels.push({
                                    center: [...centerPixel],
                                    scissor: [...scissorPixel],
                                    outside: [...outsidePixel],
                                });
                            }
                        } finally {
                            restoreFramebuffers();
                        }
                    };
                };
                wrapDraw("drawElements");
                wrapDraw("drawElementsInstanced");
            }
            return context;
        };

        (window as any).__stage3dBufferUploads = [];
        (window as any).__stage3dCompressedUploads = [];
        (window as any).__stage3dDrawPixels = [];
    });
}

async function setRenderer(browser: WebdriverIO.Browser, renderer: string) {
    await browser.execute((preferredRenderer) => {
        window.RufflePlayer ??= {};
        window.RufflePlayer.config = {
            ...window.RufflePlayer.config,
            preferredRenderer,
            logLevel: "warn",
        };
    }, renderer);
}

// Pixel-level assertions shared by all renderers. Upload-mechanics assertions
// are renderer-specific and stay in the webgl test only.
async function expectStage3dDrawState(browser: WebdriverIO.Browser) {
    const drawPixels = await browser.execute(
        () => (window as any).__stage3dDrawPixels,
    );
    const centers = drawPixels.map((draw: any) => draw.center);
    expect(centers.slice(0, 14)).to.deep.equal([
        [255, 0, 255, 255],
        [255, 0, 255, 255],
        [191, 0, 255, 255],
        [255, 0, 0, 255],
        [255, 0, 0, 255],
        [0, 0, 255, 255],
        [0, 255, 0, 255],
        [255, 0, 0, 255],
        null,
        [255, 255, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [0, 0, 255, 255],
        [0, 255, 0, 255],
    ]);
    // CompressedAlpha ATF texture (real circle.atf data): flat opaque interior
    // texel and transparent background corner, within DXT5/JPEG-XR rounding.
    // The transparent corner keeps a dark residual RGB from the ATF block's
    // color averaging (invisible with alpha blending), but alpha is 0.
    expectCloseTo(centers[14], [154, 183, 243, 255], 16);
    expectCloseTo(centers[15], [33, 40, 49, 0], 16);
    expect(centers[16]).to.equal(null);
    // Compressed cubemap: six faces sampled in +X,-X,+Y,-Y,+Z,-Z order
    const cubemapFaceChecks: Array<(c: [number, number, number]) => boolean> = [
        (c) => c[0] > 200 && c[1] < 64 && c[2] < 64, // +X: red
        (c) => c[1] > 200 && c[0] < 64 && c[2] < 64, // -X: green
        (c) => c[2] > 200 && c[0] < 64 && c[1] < 64, // +Y: blue
        (c) => c[0] > 200 && c[1] > 200 && c[2] < 64, // -Y: yellow
        (c) => c[0] > 200 && c[2] > 200 && c[1] < 64, // +Z: magenta
        (c) => c[1] > 200 && c[2] > 200 && c[0] < 64, // -Z: cyan
    ];
    cubemapFaceChecks.forEach((check, face) => {
        expect(check(centers[17 + face]), `cubemap face ${face}`).to.equal(
            true,
        );
    });
    // Streaming levels: base level 1 (green), then lowered to level 0 (red)
    expectCloseTo(centers[23], [0, 255, 0, 255], 16);
    expectCloseTo(centers[24], [255, 0, 0, 255], 16);
    // Repeated compressed upload: a second uploadCompressedTextureFromByteArray
    // call on the same texture replaces level 0 content (red -> green)
    expectCloseTo(centers[25], [255, 0, 0, 255], 16);
    expectCloseTo(centers[26], [0, 255, 0, 255], 16);
    // Mipnearest with constant UVs: LOD 0, so level 0 (red) is sampled.
    // The UV-sweep draw with mipnearest (draw 10) selects level 1 (green)
    // through screen-space derivatives instead.
    expectCloseTo(centers[27], [255, 0, 0, 255], 16);
    // Final restored frame
    expectCloseTo(centers[28], [0, 255, 0, 255], 16);
    expect(drawPixels[5].scissor).to.deep.equal([255, 0, 0, 255]);
    expect(drawPixels[6].scissor).to.deep.equal([0, 255, 0, 255]);
    expect(drawPixels[7].scissor).to.deep.equal([255, 0, 0, 255]);
    expect(drawPixels[8].samples).to.be.greaterThan(1);
    expect(drawPixels[8].scissor).to.equal(null);
    expect(drawPixels[9].scissor).to.deep.equal([255, 255, 0, 255]);
    expect(drawPixels[10].center).to.deep.equal([0, 255, 0, 255]);
    expect(drawPixels[11].center).to.deep.equal([0, 0, 255, 255]);
    expect(drawPixels[12].center).to.deep.equal([0, 0, 255, 255]);
    expect(drawPixels[13].center).to.deep.equal([0, 255, 0, 255]);
    expect(drawPixels[13].outside).to.deep.equal([0, 0, 255, 255]);
    expect(drawPixels[16].samples).to.be.greaterThan(1);
}

// Upload-mechanics assertions, specific to the webgl renderer.
async function expectUploadState(browser: WebdriverIO.Browser) {
    const uploads = await browser.execute(
        () => (window as any).__stage3dBufferUploads,
    );
    expect(uploads).to.deep.include({
        target: 0x8892,
        offset: 0,
        byteLength: 84,
    });
    expect(uploads).to.deep.include({
        target: 0x8893,
        offset: 0,
        byteLength: 6,
    });

    const compressedUploads = await browser.execute(
        () => (window as any).__stage3dCompressedUploads,
    );
    expect(compressedUploads).to.deep.equal([
        { level: 0, width: 4, height: 4, byteLength: 16 },
        { level: 1, width: 2, height: 2, byteLength: 16 },
        { level: 0, width: 16, height: 16, byteLength: 256 },
        { level: 1, width: 8, height: 8, byteLength: 64 },
        { level: 2, width: 4, height: 4, byteLength: 16 },
        // Repeated compressed upload scenario: red then green level 0
        { level: 0, width: 4, height: 4, byteLength: 16 },
        { level: 0, width: 4, height: 4, byteLength: 16 },
    ]);
}

for (const renderer of ["webgl", "wgpu-webgl", "webgpu"]) {
    it(`checks Stage3D visibility, Context3D properties, buffers, dispose, rectangle textures, readback, and rendering with ${renderer}`, async function () {
        await openTest(browser, "integration_tests/stage3d_api");
        await installStage3dHooks(browser);
        await browser.execute(() => {
            const w = window as any;
            const c = console as any;
            w.__testLogs = [];
            for (const level of ["log", "info", "warn", "error"]) {
                const original = c[level].bind(c);
                c[level] = (...args: any[]) => {
                    w.__testLogs.push(args.map(String).join(" "));
                    original(...args);
                };
            }
        });
        await setRenderer(browser, renderer);
        await injectRuffleAndWait(browser);
        const player = await browser.$("<ruffle-object>").getElement();
        await waitForPlayerToLoad(browser, player);
        const canvas = await player.shadow$("canvas");
        await browser.execute(
            (playerElement, canvasElement) => {
                const player = playerElement as any;
                const source = canvasElement as HTMLCanvasElement;
                const sampleCanvas = () => {
                    const copy = document.createElement("canvas");
                    copy.width = source.width;
                    copy.height = source.height;
                    const context = copy.getContext("2d")!;
                    context.drawImage(source, 0, 0);
                    const sample = (x: number, y: number) => [
                        ...context.getImageData(
                            Math.floor(source.width * x),
                            Math.floor(source.height * y),
                            1,
                            1,
                        ).data,
                    ];
                    return {
                        hidden: sample(0.25, 0.25),
                        visible: sample(0.75, 0.75),
                        visibleAbove: sample(0.75, 0.25),
                    };
                };
                player.__ruffle_log__ = [];
                player.ruffle().traceObserver = (msg: string) => {
                    player.__ruffle_log__.push(msg);
                    if (msg === "Context3D dispose test completed") {
                        // Preserve the visibility frame before the rendering phase runs,
                        // and start collecting GL hooks only for the rendering phase.
                        (window as any).__stage3dVisibilityPixels =
                            sampleCanvas();
                        (window as any).__stage3dBufferUploads = [];
                        (window as any).__stage3dCompressedUploads = [];
                        (window as any).__stage3dDrawPixels = [];
                    }
                    console.log(`[trace] ${msg}`);
                };
                player.ruffle().resume();
            },
            player,
            canvas,
        );
        await browser.waitUntil(
            async () =>
                await browser.execute((playerElement) => {
                    const log = (playerElement as any).__ruffle_log__ ?? [];
                    return (
                        log.includes("Context3D dispose test completed") &&
                        log.includes("Stage3D clear and present completed")
                    );
                }, player),
            { timeout: 60000 },
        );
        await throwIfError(browser);
        const traces: string[] = await browser.execute((playerElement) => {
            return (playerElement as any).__ruffle_log__ ?? [];
        }, player);
        expect(traces).to.deep.equal(EXPECTED_TRACES);

        const visibilityPixels = await browser.execute(
            () => (window as any).__stage3dVisibilityPixels,
        );
        expect(visibilityPixels.visible).to.deep.equal([255, 0, 0, 255]);
        expect(visibilityPixels.hidden).to.deep.equal([255, 255, 255, 255]);
        expect(visibilityPixels.visibleAbove).to.deep.equal([
            255, 255, 255, 255,
        ]);

        const pixel = await browser.execute((element) => {
            const source = element as HTMLCanvasElement;
            const copy = document.createElement("canvas");
            copy.width = source.width;
            copy.height = source.height;
            const context = copy.getContext("2d")!;
            context.drawImage(source, 0, 0);
            const data = context.getImageData(
                Math.floor(source.width / 2),
                Math.floor(source.height / 2),
                1,
                1,
            ).data;
            return [...data];
        }, canvas);
        expect(pixel).to.deep.equal([0, 255, 0, 255]);

        const logs: string[] = await browser.execute(
            () => (window as any).__testLogs ?? [],
        );
        if (renderer === "webgpu") {
            const usedWebGpu = logs.some((message) =>
                message.includes("Used renderer: webgpu"),
            );
            const usedFallback = logs.some(
                (message) =>
                    message.includes("Used renderer:") &&
                    !message.includes("Used renderer: webgpu"),
            );
            if (usedFallback && !usedWebGpu) {
                // The dispose and rendering assertions above still ran on the fallback.
                this.skip();
            }
            expect(
                usedWebGpu,
                `webgpu renderer not selected. Logs:\n${logs.join("\n")}`,
            ).to.equal(true);
        } else {
            await expectStage3dDrawState(browser);
            if (renderer === "webgl") {
                await expectUploadState(browser);
            }
            expect(
                logs.some((message) =>
                    message.includes(`Used renderer: ${renderer}`),
                ),
            ).to.equal(true);
        }
    });
}

it("dispatches Stage3D error when Context3D creation fails with canvas renderer", async function () {
    await openTest(browser, "integration_tests/stage3d_api");
    await browser.execute(() => {
        const w = window as any;
        const c = console as any;
        w.__testLogs = [];
        for (const level of ["log", "info", "warn", "error"]) {
            const original = c[level].bind(c);
            c[level] = (...args: any[]) => {
                w.__testLogs.push(args.map(String).join(" "));
                original(...args);
            };
        }
    });
    await browser.execute(() => {
        window.RufflePlayer ??= {};
        window.RufflePlayer.config = {
            ...window.RufflePlayer.config,
            preferredRenderer: "canvas",
            logLevel: "warn",
        };
    });
    await injectRuffleAndWait(browser);
    const player = await browser.$("<ruffle-object>").getElement();
    await waitForPlayerToLoad(browser, player);
    await setupAndPlay(browser, player);
    await browser.waitUntil(
        async () =>
            await browser.execute((playerElement) => {
                const log = (playerElement as any).__ruffle_log__ ?? [];
                return log.includes("Stage3D renderer error completed: true");
            }, player),
        { timeout: 60000 },
    );
    await throwIfError(browser);
    const traces: string[] = await browser.execute((playerElement) => {
        return (playerElement as any).__ruffle_log__ ?? [];
    }, player);
    expect(traces).to.deep.equal(EXPECTED_CANVAS_TRACES);

    const logs: string[] = await browser.execute(
        () => (window as any).__testLogs ?? [],
    );
    expect(
        logs.some((message) => message.includes("Used renderer: canvas")),
    ).to.equal(true);
});
