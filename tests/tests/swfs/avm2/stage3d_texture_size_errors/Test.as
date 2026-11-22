package {
    import flash.display.MovieClip;
    import flash.display.Stage3D;
    import flash.display3D.Context3D;
    import flash.events.Event;

    // Creates textures, cube textures and rectangle textures in the
    // compressed, compressedAlpha and bgra formats with zero, negative,
    // non-power-of-two and power-of-two sides around the 4x4 size of a
    // compression block, and traces which ones fail and with what error.
    public class Test extends MovieClip {
        private static const FORMATS:Array = ["compressed", "compressedAlpha", "bgra"];

        private static const TEXTURE_SIZES:Array = [
            {width: 1, height: 1},
            {width: 2, height: 2},
            {width: 4, height: 4},
            {width: 8, height: 2},
            {width: 2, height: 8},
            {width: 8, height: 4},
            {width: 6, height: 6},
            {width: 4, height: 6},
            {width: 2, height: 6},
            {width: 0, height: 4},
            {width: 4, height: 0},
            {width: -4, height: 4},
            {width: 4, height: -1},
            {width: 3, height: 0},
            {width: 0, height: 3}
        ];

        private static const CUBE_SIZES:Array = [1, 2, 4, 6, 0, -4];

        private static const RECTANGLE_SIZES:Array = [
            {width: 2, height: 2},
            {width: 4, height: 4},
            {width: 6, height: 6},
            {width: 0, height: 4},
            {width: 4, height: 0},
            {width: -4, height: 4}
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
            ctx.configureBackBuffer(64, 64, 0, false);

            testTextures(ctx);
            testCubeTextures(ctx);
            testRectangleTextures(ctx);

            trace("// Done");
        }

        private static function testTextures(ctx:Context3D):void {
            trace("// createTexture");

            for each (var format:String in FORMATS) {
                for each (var size:Object in TEXTURE_SIZES) {
                    traceResult(format + " " + size.width + "x" + size.height, function():void {
                        ctx.createTexture(size.width, size.height, format, false).dispose();
                    });
                }
            }
        }

        private static function testCubeTextures(ctx:Context3D):void {
            trace("// createCubeTexture");

            for each (var format:String in FORMATS) {
                for each (var size:int in CUBE_SIZES) {
                    traceResult(format + " " + size, function():void {
                        ctx.createCubeTexture(size, format, false).dispose();
                    });
                }
            }
        }

        private static function testRectangleTextures(ctx:Context3D):void {
            trace("// createRectangleTexture");

            for each (var format:String in FORMATS) {
                for each (var size:Object in RECTANGLE_SIZES) {
                    traceResult(format + " " + size.width + "x" + size.height, function():void {
                        ctx.createRectangleTexture(size.width, size.height, format, false).dispose();
                    });
                }
            }
        }

        private static function traceResult(label:String, f:Function):void {
            try {
                f();
                trace(label + " -> ok");
            } catch (e:Error) {
                trace(label + " -> " + e.getStackTrace());
            }
        }
    }
}
