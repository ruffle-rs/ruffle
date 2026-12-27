package {
    import flash.display.Bitmap;
    import flash.display.BitmapData;
    import flash.display.Sprite;

    // Tests the properties of Bitmap: which pixelSnapping values the
    // constructor and the setter accept, and how bitmapData, smoothing,
    // pixelSnapping, the size and the scale affect each other.
    //
    // Setters are tested with different initial values, so that an ignored
    // assignment can be told apart from one that sets the same value.
    public class Test extends Sprite {
        // Pairs of [label, value].
        private static const SNAPPINGS:Array = [
            ["\"never\"", "never"], ["\"always\"", "always"], ["\"auto\"", "auto"],
            ["\"Never\"", "Never"], ["\"ALWAYS\"", "ALWAYS"], ["\"Auto\"", "Auto"],
            ["\" auto\"", " auto"], ["\"foo\"", "foo"], ["\"\"", ""], ["0", 0],
            ["true", true], ["null", null], ["undefined", undefined],
            ["object", {toString: function():String {
                trace("toString called");
                return "always";
            }}]
        ];

        public function Test() {
            testPixelSnapping();
            testSmoothing();
            testBitmapData();
            testSize();
            testDispose();
            trace("// Done");
        }

        private static function testPixelSnapping():void {
            var pair:Array, bitmap:Bitmap;
            for each (var initial:String in ["never", "auto"]) {
                trace("// pixelSnapping, initially " + initial);
                for each (pair in SNAPPINGS) {
                    trace(pair[0]);
                    bitmap = new Bitmap(null, initial);
                    try {
                        bitmap.pixelSnapping = pair[1];
                    } catch (e:Error) {
                        traceError(e);
                    }
                    trace("  " + bitmap.pixelSnapping);
                }
            }

            trace("// new Bitmap(null, pixelSnapping)");
            for each (pair in SNAPPINGS) {
                trace(pair[0]);
                try {
                    bitmap = new Bitmap(null, pair[1]);
                    trace("  " + bitmap.pixelSnapping);
                } catch (e:Error) {
                    traceError(e);
                }
            }
        }

        private static function testSmoothing():void {
            trace("// smoothing");
            for each (var value:* in [true, false, 1, 0, NaN, "", "false", null, undefined, {}]) {
                var bitmap:Bitmap = new Bitmap(null, "auto", value);
                var constructed:Boolean = bitmap.smoothing;
                bitmap.smoothing = !value;
                bitmap.smoothing = value;
                trace((value is String ? "\"" + value + "\"" : String(value)) + ": " + constructed + " " + bitmap.smoothing);
            }
        }

        // Every bitmapData is assigned to a bitmap without one and to a bitmap
        // with another one, both with values of the other properties that
        // aren't the defaults.
        private static function testBitmapData():void {
            var disposed:BitmapData = new BitmapData(7, 8);
            disposed.dispose();
            var cases:Array = [
                ["null", null],
                ["undefined", undefined],
                ["bitmap data", new BitmapData(20, 30)],
                ["disposed", disposed]
            ];
            for each (var initial:BitmapData in [null, new BitmapData(4, 6)]) {
                for each (var pair:Array in cases) {
                    trace("// bitmapData = " + pair[0] + ", initially " + initial);
                    var bitmap:Bitmap = new Bitmap(initial, "never", true);
                    bitmap.scaleX = 2;
                    bitmap.rotation = 90;
                    traceState(bitmap);
                    bitmap.bitmapData = pair[1];
                    traceState(bitmap);
                    trace("same: " + (bitmap.bitmapData === pair[1]));
                }
            }

            trace("// assigning the same bitmapData again");
            bitmap = new Bitmap(new BitmapData(4, 6), "always", true);
            bitmap.bitmapData = bitmap.bitmapData;
            traceState(bitmap);

            trace("// two bitmaps with the same bitmapData");
            var other:Bitmap = new Bitmap(bitmap.bitmapData);
            traceState(other);
            trace("same: " + (bitmap.bitmapData === other.bitmapData));
        }

        private static function testSize():void {
            for each (var property:String in ["width", "height"]) {
                for each (var size:* in [0, 8, -8, 0.5, NaN]) {
                    trace("// " + property + " = " + size);
                    var bitmap:Bitmap = new Bitmap(new BitmapData(4, 6));
                    bitmap[property] = size;
                    traceState(bitmap);
                    bitmap.bitmapData = new BitmapData(20, 30);
                    traceState(bitmap);

                    trace("// " + property + " = " + size + ", without bitmapData");
                    bitmap = new Bitmap();
                    bitmap[property] = size;
                    traceState(bitmap);
                    bitmap.bitmapData = new BitmapData(20, 30);
                    traceState(bitmap);
                }
            }
        }

        private static function testDispose():void {
            trace("// disposing the bitmapData");
            var bitmapData:BitmapData = new BitmapData(4, 6);
            var bitmap:Bitmap = new Bitmap(bitmapData, "never", true);
            bitmapData.dispose();
            trace("same: " + (bitmap.bitmapData === bitmapData));
            traceState(bitmap);
            bitmap.bitmapData = bitmapData;
            traceState(bitmap);
            bitmap.bitmapData = new BitmapData(20, 30);
            traceState(bitmap);
        }

        private static function traceState(bitmap:Bitmap):void {
            trace(
                "  " + bitmap.bitmapData + ", " + bitmap.pixelSnapping
                + ", smoothing " + bitmap.smoothing
                + ", size " + round(bitmap.width) + "x" + round(bitmap.height)
                + ", scale " + round(bitmap.scaleX) + " " + round(bitmap.scaleY)
                + ", rotation " + round(bitmap.rotation)
                + ", bounds " + bitmap.getBounds(bitmap)
            );
        }

        private static function round(value:Number):Number {
            return Math.round(value * 1000) / 1000;
        }

        private static function traceError(e:Error):void {
            trace("  " + Object(e).constructor);
            trace("  " + e.getStackTrace());
        }
    }
}
