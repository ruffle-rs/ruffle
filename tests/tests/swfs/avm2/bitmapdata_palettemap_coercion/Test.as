package {
    import flash.display.BitmapData;
    import flash.display.Sprite;
    import flash.geom.Point;
    import flash.geom.Rectangle;

    // Tests how paletteMap converts the entries of its arrays to colors.
    // Each case maps one pixel and traces the resulting color:
    // 1. Values of different types as entry 0 of the red array, on a black
    //    pixel of an opaque bitmap.
    // 2. Entries with bits outside their channel, to see how the channels
    //    are combined.
    // 3. Empty arrays and missing (null) arrays.
    // 4. Entries of the alpha array, on a transparent black pixel.
    // 5. Entries with a valueOf() that traces, to see which entries are
    //    converted and in which order, also with an empty source rectangle
    //    and when one of them throws.
    // 6. Entries with a valueOf() that changes a later entry of its array,
    //    shortens it, adds an entry past its end, or adds an entry to the
    //    array of a later channel.
    // 7. Holes with Array.prototype[1] set: in a dynamic subclass of Array,
    //    and an entry removed by a valueOf() that shortens the array.
    public class Test extends Sprite {
        // The bitmap of the last mapTransparent() call, set before paletteMap
        // runs, so that it can be read after paletteMap throws.
        private var lastBitmap:BitmapData;

        public function Test() {
            testValues();
            testCombining();
            testMissingArrays();
            testAlpha();
            testValueOf();
            testChangingArray();
            testSubclassHole();
        }

        private function testValues():void {
            var cases:Array = [
                {label: "-1", value: -1},
                {label: "1.9", value: 1.9},
                {label: "-1.5", value: -1.5},
                {label: "2^32 + 0x123456", value: 4294967296 + 0x123456},
                {label: "NaN", value: NaN},
                {label: "Infinity", value: Infinity},
                {label: "-Infinity", value: -Infinity},
                {label: "\"0x123456\"", value: "0x123456"},
                {label: "\" 12 \"", value: " 12 "},
                {label: "\"1e3\"", value: "1e3"},
                {label: "\"abc\"", value: "abc"},
                {label: "\"\"", value: ""},
                {label: "null", value: null},
                {label: "undefined", value: undefined},
                {label: "true", value: true},
                {label: "false", value: false},
                {label: "[5]", value: [5]},
                {label: "object with valueOf 42", value: {valueOf: function():* { return 42; }}},
                {label: "object with toString \"7\"", value: {toString: function():String { return "7"; }}},
                {label: "plain object", value: {}}
            ];

            for (var i:int = 0; i < cases.length; i++) {
                var label:String = cases[i].label;
                var value:* = cases[i].value;
                trace(label + ": " + mapOpaque(0x000000, [value], [], []));
            }
        }

        private function testCombining():void {
            trace("red 0x00FF00FF, others empty: " + mapOpaque(0x000000, [0x00FF00FF], [], []));
            trace("green 0x0000FF00, blue 0x00000100: " + mapOpaque(0x000000, [], [0x0000FF00], [0x00000100]));
            trace("red 0xFFFFFFFF, green 2: " + mapOpaque(0x000000, [0xFFFFFFFF], [2], []));
        }

        private function testMissingArrays():void {
            trace("0x102030, red empty, green and blue null: " + mapOpaque(0x102030, [], null, null));
            trace("0x102030, all null: " + mapOpaque(0x102030, null, null, null));
        }

        private function testAlpha():void {
            trace("alpha 0xFF123456, others empty: " + mapTransparent([], [], [], [0xFF123456]));
            trace("alpha 0xFF000000, red 0x00123456: " + mapTransparent([0x00123456], [], [], [0xFF000000]));
        }

        private function testValueOf():void {
            trace("two entries in every array:");
            trace("  " + mapTransparent(
                [tracer("red", 0, 0x100000), tracer("red", 1, 0x200000)],
                [tracer("green", 0, 0x100), tracer("green", 1, 0x200)],
                [tracer("blue", 0, 0x5), tracer("blue", 1, 0x6)],
                [tracer("alpha", 0, 0xFF000000), tracer("alpha", 1, 0xEE000000)]));

            trace("same with an empty source rectangle:");
            trace("  " + mapTransparent(
                [tracer("red", 0, 0x100000), tracer("red", 1, 0x200000)],
                [tracer("green", 0, 0x100), tracer("green", 1, 0x200)],
                [tracer("blue", 0, 0x5), tracer("blue", 1, 0x6)],
                [tracer("alpha", 0, 0xFF000000), tracer("alpha", 1, 0xEE000000)],
                new Rectangle(0, 0, 0, 0)));

            trace("red entry 1 throws:");
            try {
                mapTransparent([tracer("red", 0, 0x100000), thrower("red", 1), tracer("red", 2, 0x300000)],
                    [tracer("green", 0, 0x100)], [], [tracer("alpha", 0, 0xFF000000)]);
                trace("  no error");
            } catch (e:Error) {
                trace("  caught: " + e.message);
            }

            trace("  color: " + hex(lastBitmap.getPixel32(0, 0), 8));
        }

        private function testChangingArray():void {
            var red:Array = [null, 0x110000];
            red[0] = {valueOf: function():* {
                red[1] = 0x220000;

                return 0;
            }};

            trace("red entry 0 changes entry 1, pixel 0x010000: " + mapOpaque(0x010000, red, [], []));

            var shortened:Array = [null, 0x110000];
            shortened[0] = {valueOf: function():* {
                shortened.length = 1;

                return 0;
            }};

            trace("red entry 0 shortens the array, pixel 0x010000: " + mapOpaque(0x010000, shortened, [], []));

            var grown:Array = [null];
            grown[0] = {valueOf: function():* {
                grown[1] = 0x220000;

                return 0;
            }};

            trace("red entry 0 adds entry 1, pixel 0x010000: " + mapOpaque(0x010000, grown, [], []));

            var green:Array = [];
            var redPushingGreen:Array = [{valueOf: function():* {
                green.push(0x002200);

                return 0;
            }}];

            trace("red entry 0 adds green entry 0, pixel 0x000000: " + mapOpaque(0x000000, redPushingGreen, green, []));
        }

        private function testSubclassHole():void {
            Array.prototype[1] = 0x770000;

            var dynamicArray:DynamicArray = new DynamicArray();
            dynamicArray.push(0x110000, 0x220000, 0x330000);
            delete dynamicArray[1];
            trace("dynamic subclass with a hole at 1, pixel 0x010000: " + mapOpaque(0x010000, dynamicArray, [], []));

            var shortened:Array = [null, 0x110000];
            shortened[0] = {valueOf: function():* {
                shortened.length = 1;

                return 0;
            }};

            trace("red entry 0 shortens the array, pixel 0x010000: " + mapOpaque(0x010000, shortened, [], []));

            delete Array.prototype[1];
        }

        // Maps a pixel of the given color in an opaque bitmap, with the
        // identity mapping for alpha.
        private function mapOpaque(color:uint, red:Array, green:Array, blue:Array):String {
            var bitmap:BitmapData = new BitmapData(1, 1, false, color);
            bitmap.paletteMap(bitmap, new Rectangle(0, 0, 1, 1), new Point(0, 0), red, green, blue, null);

            return hex(bitmap.getPixel(0, 0), 6);
        }

        // Maps a transparent black pixel in a transparent bitmap.
        private function mapTransparent(red:Array, green:Array, blue:Array, alpha:Array, rect:Rectangle = null):String {
            var bitmap:BitmapData = new BitmapData(1, 1, true, 0x00000000);
            lastBitmap = bitmap;
            bitmap.paletteMap(bitmap, rect ? rect : new Rectangle(0, 0, 1, 1), new Point(0, 0), red, green, blue, alpha);

            return hex(bitmap.getPixel32(0, 0), 8);
        }

        private function tracer(channel:String, index:int, value:uint):Object {
            return {valueOf: function():* {
                trace("  valueOf " + channel + "[" + index + "]");

                return value;
            }};
        }

        private function thrower(channel:String, index:int):Object {
            return {valueOf: function():* {
                trace("  valueOf " + channel + "[" + index + "] throws");

                throw new Error("thrown by " + channel + "[" + index + "]");
            }};
        }

        private function hex(value:uint, digits:int):String {
            var s:String = value.toString(16).toUpperCase();
            while (s.length < digits) {
                s = "0" + s;
            }

            return "0x" + s;
        }
    }
}

dynamic class DynamicArray extends Array {
}
