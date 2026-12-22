package {
    import flash.display.BitmapData;
    import flash.display.Sprite;
    import flash.geom.Point;
    import flash.geom.Rectangle;

    // Tests BitmapData.merge with every combination of a source channel
    // value, a destination channel value and a multiplier (see grid()), and
    // with transparent bitmaps, of both alphas and the color and alpha
    // multipliers. Multipliers include values outside 0..256, negative
    // values and values outside the uint range.
    //
    // Every combination of a source rectangle and a destination point is
    // tested horizontally (including fractional, negative, NaN and out of
    // bounds values), and a subset of them vertically. Merging a bitmap
    // with itself uses overlapping regions in all directions. Errors are
    // tested with every combination of a disposed this, a null or disposed
    // source, and null rectangles and points.
    public class Test extends Sprite {
        private static const MULTS:Array = [
            0, 1, 2, 64, 127, 128, 129, 192, 254, 255, 256, 257, 300, 511,
            512, 513, -1, -256, 0x80000000, 0xFFFFFFFF, 4294967552, NaN, 1.9,
            -0.5
        ];

        public function Test() {
            var m:*, cm:*, am:*;

            trace("// color: source x destination x multiplier");
            var colors:Array = [0, 1, 2, 0x7F, 0x80, 0x81, 0xFE, 0xFF];
            for each (m in MULTS) {
                trace("multiplier " + m);
                grid(false, colors, colors, 0x10101, 0x10101, m, m, m, m);
            }

            trace("// alpha: source alpha x destination alpha x color multiplier x alpha multiplier");
            var alphas:Array = [0, 1, 0x7F, 0x80, 0xFE, 0xFF];
            for each (cm in [0, 128, 256, 257]) {
                for each (am in [0, 1, 128, 255, 256, 257, -1]) {
                    trace("color multiplier " + cm + ", alpha multiplier " + am);
                    grid(true, alphas, alphas, 0x1000000, 0x1000000, cm, cm, cm, am);
                }
            }

            trace("// each channel with its own multiplier");
            var perms:Array = [[0, 64, 128, 192], [192, 128, 64, 0], [64, 0, 192, 128]];
            for each (var transparent:Boolean in [false, true]) {
                for each (var mults:Array in perms) {
                    var dst:BitmapData = new BitmapData(1, 1, transparent, 0x00000000);
                    var src:BitmapData = new BitmapData(1, 1, transparent, 0xFFFFFFFF);
                    dst.merge(src, src.rect, new Point(), mults[0], mults[1], mults[2], mults[3]);
                    trace("transparent " + transparent + ", " + mults + ": " + hex(dst.getPixel32(0, 0)));
                }
            }

            trace("// transparency of source x destination");
            for each (var srcTransparent:Boolean in [false, true]) {
                for each (var dstTransparent:Boolean in [false, true]) {
                    for each (m in [128, 256]) {
                        dst = new BitmapData(1, 1, dstTransparent, 0x400000FF);
                        src = new BitmapData(1, 1, srcTransparent, 0x80FF0000);
                        trace("source " + hex(src.getPixel32(0, 0)) + ", destination " + hex(dst.getPixel32(0, 0)) + ", multiplier " + m);
                        dst.merge(src, src.rect, new Point(), m, m, m, m);
                        trace("  " + hex(dst.getPixel32(0, 0)));
                    }
                }
            }

            trace("// source rectangle x destination point");
            var rects:Array = [
                [0, 4], [1, 2], [-1, 3], [-2, 2], [-2, 3], [3, 4], [4, 1],
                [0.5, 2], [0.9, 2], [1.5, 2], [2.5, 1], [-0.5, 2], [-1.5, 3],
                [1, 0], [1, 0.4], [1, 0.5], [1, 1.4], [1, 1.5], [1, 2.5],
                [1, -0.5], [1, -1], [2, -2], [3, -5], [0, 1000], [0, 1e10],
                [1, NaN], [NaN, 2], [Infinity, 2], [0, Infinity],
                [-1e10, 2e10], [0x7FFFFFFF, 2], [-0x80000000, 0x80000002]
            ];
            var points:Array = [0, 1, -1, 3, 4, 0.5, 0.9, 1.5, -0.5, -0.9, -1.5, NaN, Infinity, 0x80000000];
            var r:Array, p:*;
            for each (r in rects) {
                for each (p in points) {
                    clip(4, 1, new Rectangle(r[0], 0, r[1], 1), new Point(p, 0));
                }
            }
            for each (r in [[0, 4], [1, 2], [-1, 3], [0.5, 2], [0.9, 2], [1, -1], [1, NaN], [NaN, 2]]) {
                for each (p in [0, 1, -1, 0.9, -0.9, NaN]) {
                    clip(1, 4, new Rectangle(0, r[0], 1, r[1]), new Point(0, p));
                }
            }

            trace("// same bitmap");
            var regions:Array = [
                [0, 0, 5, 1, 1, 0], [1, 0, 5, 1, 0, 0], [0, 0, 1, 5, 0, 1],
                [0, 1, 1, 5, 0, 0], [0, 0, 4, 4, 2, 2], [2, 2, 4, 4, 0, 0],
                [0, 0, 6, 6, 0, 0]
            ];
            for each (var region:Array in regions) {
                for each (m in [128, 256]) {
                    dst = make(6, 6);
                    var rect:Rectangle = new Rectangle(region[0], region[1], region[2], region[3]);
                    var point:Point = new Point(region[4], region[5]);
                    trace(rect + " -> " + point + ", multiplier " + m);
                    dst.merge(dst, rect, point, m, m, m, m);
                    dump(dst);
                }
            }

            trace("// errors");
            for each (var self:String in ["valid", "disposed"]) {
                for each (var source:String in ["valid", "null", "disposed", "this"]) {
                    for each (var hasRect:Boolean in [true, false]) {
                        for each (var hasPoint:Boolean in [true, false]) {
                            error(self, source, hasRect, hasPoint);
                        }
                    }
                }
            }
        }

        // Rows of the traced grid stand for source values, columns for
        // destination values.
        private static function grid(transparent:Boolean, srcValues:Array, dstValues:Array, srcScale:uint, dstScale:uint, rm:*, gm:*, bm:*, am:*):void {
            var src:BitmapData = new BitmapData(dstValues.length, srcValues.length, transparent, 0);
            var dst:BitmapData = new BitmapData(dstValues.length, srcValues.length, transparent, 0);
            for (var y:int = 0; y < srcValues.length; y++) {
                for (var x:int = 0; x < dstValues.length; x++) {
                    if (transparent) {
                        src.setPixel32(x, y, srcValues[y] * srcScale | 0xFF8000);
                        dst.setPixel32(x, y, dstValues[x] * dstScale | 0x0080FF);
                    } else {
                        src.setPixel(x, y, srcValues[y] * srcScale);
                        dst.setPixel(x, y, dstValues[x] * dstScale);
                    }
                }
            }
            dst.merge(src, src.rect, new Point(), rm, gm, bm, am);
            dump(dst);
        }

        // Merges with all multipliers at 256 and traces the destination pixels.
        private static function clip(width:int, height:int, rect:Rectangle, point:Point):void {
            var src:BitmapData = new BitmapData(width, height, false, 0);
            var dst:BitmapData = new BitmapData(width, height, false, 0);
            var line:String = "";
            for (var i:int = 0; i < width * height; i++) {
                src.setPixel(i % width, int(i / width), 0xA0 + i);
                dst.setPixel(i % width, int(i / width), 0x10 + i);
            }
            dst.merge(src, rect, point, 256, 256, 256, 256);
            for (i = 0; i < width * height; i++) {
                line += " " + (dst.getPixel(i % width, int(i / width))).toString(16);
            }
            trace(rect + " -> " + point + ":" + line);
        }

        private static function error(self:String, source:String, hasRect:Boolean, hasPoint:Boolean):void {
            var dst:BitmapData = new BitmapData(2, 2, false, 0x000000);
            var src:BitmapData = new BitmapData(2, 2, false, 0xFFFFFF);
            var arg:BitmapData = src;
            if (source == "null") {
                arg = null;
            } else if (source == "this") {
                arg = dst;
            }
            if (source == "disposed") {
                src.dispose();
            }
            if (self == "disposed") {
                dst.dispose();
            }
            trace(self + " this, " + source + " source, rectangle " + hasRect + ", point " + hasPoint);
            try {
                dst.merge(arg, hasRect ? new Rectangle(0, 0, 2, 2) : null, hasPoint ? new Point(1, 0) : null, 256, 256, 256, 256);
                trace("  no error");
            } catch (e:Error) {
                trace("  " + Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
            if (self == "valid") {
                trace("  " + hex(dst.getPixel32(0, 0)) + " " + hex(dst.getPixel32(1, 0)));
            }
        }

        private static function make(width:int, height:int):BitmapData {
            var bitmap:BitmapData = new BitmapData(width, height, false, 0);
            for (var y:int = 0; y < height; y++) {
                for (var x:int = 0; x < width; x++) {
                    bitmap.setPixel(x, y, (x * 0x20) << 8 | y * 0x20);
                }
            }
            return bitmap;
        }

        private static function dump(bitmap:BitmapData):void {
            for (var y:int = 0; y < bitmap.height; y++) {
                var line:String = " ";
                for (var x:int = 0; x < bitmap.width; x++) {
                    line += " " + hex(bitmap.transparent ? bitmap.getPixel32(x, y) : bitmap.getPixel(x, y));
                }
                trace(line);
            }
        }

        private static function hex(value:uint):String {
            var s:String = value.toString(16);
            while (s.length < 8) {
                s = "0" + s;
            }
            return s;
        }
    }
}
