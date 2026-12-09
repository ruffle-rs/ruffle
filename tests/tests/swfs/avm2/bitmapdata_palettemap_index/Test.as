package {
    import flash.display.BitmapData;
    import flash.display.Sprite;
    import flash.geom.Point;
    import flash.geom.Rectangle;

    // Maps red values through paletteMap and traces which entry of the red
    // array each value takes: a full inverting array, an array with only
    // three entries, one with a hole, and the same one with entries on
    // Array.prototype at the hole and past the end.
    public class Test extends Sprite {
        public function Test() {
            var inverting:Array = [];
            for (var i:int = 0; i < 256; i++) {
                inverting.push((255 - i) << 16);
            }
            run("inverting", inverting);

            run("three entries", [10 << 16, 20 << 16, 30 << 16]);

            var holey:Array = [10 << 16, 20 << 16, 30 << 16];
            delete holey[1];
            run("hole at 1", holey);

            // Last, since it changes every array.
            Array.prototype[1] = 77 << 16;
            Array.prototype[5] = 88 << 16;
            run("hole at 1, Array.prototype at 1 and 5", holey);
        }

        private function run(name:String, red:Array):void {
            var values:Array = [0, 1, 2, 3, 5, 100, 255];
            var results:Array = [];

            // Not for-each, which would also enumerate Array.prototype.
            for (var i:int = 0; i < values.length; i++) {
                var value:int = values[i];
                var bitmap:BitmapData = new BitmapData(1, 1, false, value << 16);
                bitmap.paletteMap(bitmap, new Rectangle(0, 0, 1, 1), new Point(0, 0), red);
                results.push(value + " -> " + ((bitmap.getPixel(0, 0) >> 16) & 0xFF));
            }

            trace(name + ": " + results.join(", "));
        }
    }
}
