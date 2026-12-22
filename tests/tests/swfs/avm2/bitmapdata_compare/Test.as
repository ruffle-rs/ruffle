package {
    import flash.display.BitmapData;
    import flash.display.Sprite;

    // Tests BitmapData.compare. Compares every combination of a pixel of
    // this and a pixel of the argument, with channel values around the byte
    // boundaries, alphas, and opaque and transparent bitmaps. Then covers
    // the returned object, and every combination of different sizes with
    // disposed and null bitmaps.
    public class Test extends Sprite {
        public function Test() {
            var values:Array, row:Array, col:Array, i:int;

            trace("// opaque: channel values");
            values = [0x000000, 0x010101, 0x7F7F7F, 0x808080, 0xFFFFFF];
            grid(false, false, values, values);

            trace("// opaque: one channel differs");
            values = [0x102030, 0x112030, 0x102130, 0x102031, 0x0F2030, 0xFF2030];
            grid(false, false, values, values);

            trace("// transparent: alpha, same color");
            values = [];
            for each (i in [0, 1, 0x7F, 0x80, 0xFE, 0xFF]) {
                values.push(uint(i << 24 | 0x804020));
            }
            grid(true, true, values, values);

            trace("// transparent: alpha x color");
            row = [0xFF804020, 0x80804020, 0x01804020, 0x00804020];
            col = [0xFF804020, 0xFF814020, 0xFF7F4020, 0x80814020, 0x407F4020, 0x01814020, 0x00000000, 0x00FFFFFF];
            grid(true, true, row, col);

            trace("// transparency of this x other");
            row = [0xFF804020, 0x80804020, 0x00000000];
            col = [0xFF804020, 0xFF814020, 0x80804020, 0x00000000];
            for each (var thisTransparent:Boolean in [false, true]) {
                for each (var otherTransparent:Boolean in [false, true]) {
                    trace("this transparent " + thisTransparent + ", other transparent " + otherTransparent);
                    grid(thisTransparent, otherTransparent, row, col);
                }
            }

            trace("// result");
            var a:BitmapData = new BitmapData(2, 1, false, 0x000000);
            var b:BitmapData = new BitmapData(2, 1, false, 0x000000);
            b.setPixel(1, 0, 0x123456);
            var r1:* = a.compare(b);
            var r2:* = a.compare(b);
            trace("class " + Object(r1).constructor + ", " + r1.width + "x" + r1.height + ", transparent " + r1.transparent + ", same object " + (r1 == r2));
            trace("pixels " + hex(r1.getPixel32(0, 0)) + " " + hex(r1.getPixel32(1, 0)));
            trace("reversed " + hex(b.compare(a).getPixel32(1, 0)));
            trace("self " + a.compare(a));
            trace("clone " + a.compare(a.clone()));
            var m:MyBitmapData = new MyBitmapData(2, 1, false, 0x000000);
            trace("subclass " + a.compare(m) + " " + m.compare(a));
            m.setPixel(0, 0, 0xFFFFFF);
            trace("subclass " + Object(m.compare(a)).constructor + " " + Object(a.compare(m)).constructor);

            trace("// sizes and invalid bitmaps");
            var sizes:Array = [[2, 2], [3, 2], [2, 3], [3, 3], [1, 1]];
            for each (var size:Array in sizes) {
                for each (var thisState:String in ["valid", "disposed"]) {
                    for each (var otherState:String in ["valid", "disposed", "null"]) {
                        run(size, thisState, otherState);
                    }
                }
            }
            run([2, 2], "disposed", "this");
        }

        private static function run(size:Array, thisState:String, otherState:String):void {
            var a:BitmapData = new BitmapData(2, 2, false, 0x000000);
            var b:BitmapData = otherState == "null" ? null : new BitmapData(size[0], size[1], false, 0xFFFFFF);
            if (otherState == "this") {
                b = a;
            }
            if (thisState == "disposed") {
                a.dispose();
            }
            if (otherState == "disposed") {
                b.dispose();
            }
            var desc:String = thisState + " 2x2 this, " + otherState + " " + size[0] + "x" + size[1] + " other";
            try {
                var result:* = a.compare(b);
                trace(desc + ": " + (result is BitmapData ? "BitmapData" : result));
            } catch (e:Error) {
                trace(desc + ":");
                trace("  " + Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
        }

        // Compares bitmaps whose rows (this) and columns (the argument) have
        // the given colors. Traces a line per row: "this pixel: argument
        // pixel=result pixel ...".
        private static function grid(thisTransparent:Boolean, otherTransparent:Boolean, rows:Array, cols:Array):void {
            var a:BitmapData = new BitmapData(cols.length, rows.length, thisTransparent, 0);
            var b:BitmapData = new BitmapData(cols.length, rows.length, otherTransparent, 0);
            for (var y:int = 0; y < rows.length; y++) {
                for (var x:int = 0; x < cols.length; x++) {
                    a.setPixel32(x, y, rows[y]);
                    b.setPixel32(x, y, cols[x]);
                }
            }
            var result:* = a.compare(b);
            for (y = 0; y < rows.length; y++) {
                var line:String = hex(a.getPixel32(0, y)) + ":";
                for (x = 0; x < cols.length; x++) {
                    if (result is BitmapData) {
                        line += " " + hex(b.getPixel32(x, y)) + "=" + hex(result.getPixel32(x, y));
                    } else {
                        line += " " + hex(b.getPixel32(x, y)) + "=" + result;
                    }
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
