package {
    import flash.display.BitmapData;
    import flash.display.MovieClip;
    import flash.display.Stage3D;
    import flash.display3D.Context3D;
    import flash.display3D.Context3DBlendFactor;
    import flash.display3D.Context3DVertexBufferFormat;
    import flash.display3D.IndexBuffer3D;
    import flash.display3D.Program3D;
    import flash.display3D.VertexBuffer3D;
    import flash.display3D.textures.CubeTexture;
    import flash.display3D.textures.RectangleTexture;
    import flash.display3D.textures.Texture;
    import flash.events.Event;
    import flash.utils.ByteArray;
    import flash.utils.Endian;

    // Uploads bitmaps that are smaller or larger than an 8x8 texture, after
    // first uploading an opaque blue 8x8 bitmap, then draws the texture with
    // nearest sampling and alpha blending over a magenta background, one
    // texel per 8x8 pixels, and traces the colour of each texel.
    public class Test extends MovieClip {
        private static const TEXTURE_SIZE:int = 8;
        private static const TEXEL_PIXELS:int = 8;

        private static const BLUE:uint = 0xff0000ff;
        private static const RED:uint = 0xffff0000;

        // The sampler format of each texture format: rgba, dxt1 and dxt5.
        private static const SAMPLER_FORMATS:Object = {bgra: 0, compressed: 1, compressedAlpha: 2};

        // Gradient bitmaps show which part of the bitmap ends up where. The
        // compressed formats use pure red, which DXT stores exactly.
        private static const CASES:Array = [
            {format: "bgra", width: 4, height: 4, gradient: true},
            {format: "bgra", width: 6, height: 6, gradient: true},
            {format: "bgra", width: 1, height: 1, gradient: true},
            {format: "bgra", width: 16, height: 16, gradient: true},
            {format: "bgra", width: 16, height: 4, gradient: true},
            {format: "compressed", width: 16, height: 16, gradient: false},
            {format: "compressedAlpha", width: 6, height: 6, gradient: false},
            {format: "compressedAlpha", width: 2, height: 2, gradient: false},
            {format: "compressedAlpha", width: 4, height: 8, gradient: false},
            {format: "compressedAlpha", width: 16, height: 16, gradient: false}
        ];

        private var stage3D:Stage3D;

        public function Test() {
            stage3D = stage.stage3Ds[0];
            stage3D.addEventListener(Event.CONTEXT3D_CREATE, contextCreated);
            stage3D.requestContext3D("auto", "standard");
        }

        private function contextCreated(event:Event):void {
            var ctx:Context3D = stage3D.context3D;
            ctx.enableErrorChecking = true;
            var backBufferSize:int = TEXTURE_SIZE * TEXEL_PIXELS;
            ctx.configureBackBuffer(backBufferSize, backBufferSize, 0, false);
            ctx.setBlendFactors(Context3DBlendFactor.SOURCE_ALPHA, Context3DBlendFactor.ONE_MINUS_SOURCE_ALPHA);

            var indices:IndexBuffer3D = ctx.createIndexBuffer(6);
            indices.uploadFromVector(Vector.<uint>([0, 1, 2, 0, 2, 3]), 0, 6);
            var vertices:VertexBuffer3D = ctx.createVertexBuffer(4, 5);
            vertices.uploadFromVector(Vector.<Number>([
                -1, -1, 0, 0, 1,
                1, -1, 0, 1, 1,
                1, 1, 0, 1, 0,
                -1, 1, 0, 0, 0
            ]), 0, 4);
            ctx.setVertexBufferAt(0, vertices, 0, Context3DVertexBufferFormat.FLOAT_3);
            ctx.setVertexBufferAt(1, vertices, 3, Context3DVertexBufferFormat.FLOAT_2);

            for each (var testCase:Object in CASES) {
                drawCase(ctx, indices, testCase);
            }

            uploadDisposedBitmaps(ctx);

            trace("// Done");
        }

        private static function drawCase(ctx:Context3D, indices:IndexBuffer3D, testCase:Object):void {
            var texture:Texture = ctx.createTexture(TEXTURE_SIZE, TEXTURE_SIZE, testCase.format, false);
            texture.uploadFromBitmapData(new BitmapData(TEXTURE_SIZE, TEXTURE_SIZE, true, BLUE));
            texture.uploadFromBitmapData(makeBitmap(testCase.width, testCase.height, testCase.gradient));

            // mov op, va0
            // mov v0, va1
            var vertexShader:ByteArray = agal(0, [
                [MOV, [OUTPUT, 0], [ATTRIBUTE, 0], null],
                [MOV, [VARYING, 0], [ATTRIBUTE, 1], null]
            ]);
            // tex oc, v0, fs0 <2d,clamp,nearest,mipnone,format>
            var fragmentShader:ByteArray = agal(1, [
                [TEX, [OUTPUT, 0], [VARYING, 0], [SAMPLER, 0, SAMPLER_FORMATS[testCase.format]]]
            ]);
            var program:Program3D = ctx.createProgram();
            program.upload(vertexShader, fragmentShader);

            ctx.setProgram(program);
            ctx.setTextureAt(0, texture);
            ctx.clear(1, 0, 1, 1);
            ctx.drawTriangles(indices, 0, 2);

            var result:BitmapData = new BitmapData(TEXTURE_SIZE * TEXEL_PIXELS, TEXTURE_SIZE * TEXEL_PIXELS, false, 0);
            ctx.drawToBitmapData(result);
            trace("// " + testCase.format + ", " + testCase.width + "x" + testCase.height + " bitmap");
            traceTexels(result);

            ctx.setTextureAt(0, null);
            texture.dispose();
            program.dispose();
        }

        private static function makeBitmap(width:int, height:int, gradient:Boolean):BitmapData {
            var bitmap:BitmapData = new BitmapData(width, height, true, RED);

            if (gradient) {
                for (var y:int = 0; y < height; y++) {
                    for (var x:int = 0; x < width; x++) {
                        bitmap.setPixel32(x, y, 0xff000040 | ((x * 16 + 8) << 16) | ((y * 16 + 8) << 8));
                    }
                }
            }

            return bitmap;
        }

        private static function uploadDisposedBitmaps(ctx:Context3D):void {
            trace("// Disposed bitmaps");
            var bitmap:BitmapData = new BitmapData(4, 4);
            bitmap.dispose();

            var texture:Texture = ctx.createTexture(TEXTURE_SIZE, TEXTURE_SIZE, "bgra", false);
            tryUpload("Texture", function():void { texture.uploadFromBitmapData(bitmap); });

            var cubeTexture:CubeTexture = ctx.createCubeTexture(TEXTURE_SIZE, "bgra", false);
            tryUpload("CubeTexture", function():void { cubeTexture.uploadFromBitmapData(bitmap, 0); });

            var rectangleTexture:RectangleTexture = ctx.createRectangleTexture(TEXTURE_SIZE, TEXTURE_SIZE, "bgra", false);
            tryUpload("RectangleTexture", function():void { rectangleTexture.uploadFromBitmapData(bitmap); });
        }

        private static function tryUpload(label:String, upload:Function):void {
            try {
                upload();
                trace(label + ": uploaded");
            } catch (e:Error) {
                trace(label + ": " + e.getStackTrace());
            }
        }

        private static function traceTexels(result:BitmapData):void {
            for (var y:int = 0; y < TEXTURE_SIZE; y++) {
                var row:Array = [];

                for (var x:int = 0; x < TEXTURE_SIZE; x++) {
                    var colour:uint = result.getPixel(x * TEXEL_PIXELS + TEXEL_PIXELS / 2, y * TEXEL_PIXELS + TEXEL_PIXELS / 2);
                    row.push(("00000" + colour.toString(16)).substr(-6));
                }

                trace(row.join(" "));
            }
        }

        private static const MOV:uint = 0x00;
        private static const TEX:uint = 0x28;

        private static const ATTRIBUTE:uint = 0;
        private static const OUTPUT:uint = 3;
        private static const VARYING:uint = 4;
        private static const SAMPLER:uint = 5;

        // Assembles AGAL bytecode, so the test doesn't need an assembler. Each
        // instruction is [opcode, destination, source1, source2], where the
        // destination and sources are [registerType, register], source2 can be
        // null, and a texture sampler is [SAMPLER, register, format], with 2D
        // sampling, clamping, nearest filtering and without mipmaps.
        private static function agal(programType:uint, instructions:Array):ByteArray {
            var code:ByteArray = new ByteArray();
            code.endian = Endian.LITTLE_ENDIAN;
            code.writeByte(0xA0);
            code.writeUnsignedInt(1);
            code.writeByte(0xA1);
            code.writeByte(programType);

            for each (var instruction:Array in instructions) {
                code.writeUnsignedInt(instruction[0]);
                code.writeShort(instruction[1][1]);
                code.writeByte(0x0F); // Write mask: xyzw
                code.writeByte(instruction[1][0]);
                writeSource(code, instruction[2]);
                writeSource(code, instruction[3]);
            }

            return code;
        }

        private static function writeSource(code:ByteArray, source:Array):void {
            if (source == null) {
                code.writeUnsignedInt(0);
                code.writeUnsignedInt(0);
            } else if (source[0] == SAMPLER) {
                code.writeShort(source[1]);
                code.writeShort(0); // LOD bias
                code.writeByte(SAMPLER);
                code.writeByte(source[2]); // Format, 2D
                code.writeByte(0); // No special flags, clamping
                code.writeByte(0); // Nearest filtering, no mipmaps
            } else {
                code.writeShort(source[1]);
                code.writeByte(0); // Indirect offset
                code.writeByte(0xE4); // Swizzle: xyzw
                code.writeByte(source[0]);
                code.writeByte(0);
                code.writeShort(0);
            }
        }
    }
}
