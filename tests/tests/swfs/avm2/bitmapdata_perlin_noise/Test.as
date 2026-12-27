package {
    import flash.display.BitmapData;
    import flash.display.Sprite;
    import flash.geom.Point;

    // Tests BitmapData.perlinNoise with various values of each argument.
    //
    // The main subject is the offsets array: its length relative to the
    // number of octaves, elements that aren't points, and coordinates that
    // are fractional, large or not finite. Every array is used with and
    // without stitching. The remaining arguments are tested separately.
    //
    // Every call uses a new bitmap filled with a solid color, and all its
    // pixels are traced afterwards.
    public class Test extends Sprite {
        public function Test() {
            testOffsets();
            testLargeOffsets();
            testBases();
            testOctaves();
            testSeeds();
            testChannels();
            testDisposed();
            trace("// Done");
        }

        private static function testOffsets():void {
            var holes:Array = [];
            holes[1] = new Point(1.5, 2.5);

            // Pairs of [label, offsets].
            var cases:Array = [
                ["null", null],
                ["empty", []],
                ["zeros", [new Point(), new Point()]],
                ["one point", [new Point(1, 2)]],
                ["two points", [new Point(1, 2), new Point(3, -4)]],
                ["three points", [new Point(1, 2), new Point(3, -4), new Point(5, 6)]],
                ["same point twice", [new Point(1, 2), new Point(1, 2)]],
                ["fractional", [new Point(0.5, 0.25), new Point(-0.75, 1.1)]],
                ["large", [new Point(1000, -1000), new Point(100000.5, 3)]],
                ["huge", [new Point(1e10, -1e10), new Point(0, 0)]],
                ["NaN", [new Point(NaN, 1), new Point(1, NaN)]],
                ["Infinity", [new Point(Infinity, 1), new Point(1, -Infinity)]],
                ["null element", [null, new Point(1.5, 2.5)]],
                ["undefined element", [undefined, new Point(1.5, 2.5)]],
                ["hole", holes],
                ["plain object", [{x: 1, y: 2}, new Point(1.5, 2.5)]],
                ["number", [5, new Point(1.5, 2.5)]],
                ["string", ["(x=1, y=2)", new Point(1.5, 2.5)]],
                ["array element", [[1, 2], new Point(1.5, 2.5)]],
                ["subclass", [new MyPoint(1, 2), new MyPoint(3, -4)]]
            ];

            for each (var stitch:Boolean in [false, true]) {
                for each (var pair:Array in cases) {
                    noise("offsets: " + pair[0] + ", stitch " + stitch, 3, 5, 2, 10, stitch, true, 7, false, pair[1]);
                }
            }
        }

        // Offsets for which the position in the noise, i.e.
        // (pixel + offset) / base, is close to the limits of int or past them,
        // on each axis and in both directions. The limits are also tested
        // lowered by 4096, which the reference implementation of this noise
        // (feTurbulence in SVG) adds to positions.
        //
        // The base is a power of two, so that positions near the limits are
        // exact, and both sides of the bitmap are its multiples, so that
        // stitching doesn't need to adjust it.
        private static function testLargeOffsets():void {
            var base:Number = 4;
            for each (var stitch:Boolean in [false, true]) {
                for each (var position:Number in [
                    1e6, 2147479551, 2147479552, 2147483646, 2147483647,
                    2147483648, 4294967296, 1e10, 1e300, Infinity
                ]) {
                    for each (var signed:Number in [position, -position]) {
                        noise("position " + signed + ", 0.25, stitch " + stitch, base, base, 1, 10, stitch, true, 7, false, [new Point(signed * base, 1)], true, 4);
                        noise("position 0.25, " + signed + ", stitch " + stitch, base, base, 1, 10, stitch, true, 7, false, [new Point(1, signed * base)], true, 4);
                    }
                }
            }
        }

        private static function testBases():void {
            for each (var stitch:Boolean in [false, true]) {
                for each (var base:* in [0, 1, 2.5, -3, 1000, 1e-5, 1e-10, -1e-10, NaN, Infinity, -Infinity, undefined, "3"]) {
                    noise("baseX " + describe(base) + ", stitch " + stitch, base, 5, 1, 10, stitch, true, 7, false, null);
                    noise("baseY " + describe(base) + ", stitch " + stitch, 5, base, 1, 10, stitch, true, 7, false, null);
                }
            }
        }

        private static function testOctaves():void {
            for each (var octaves:* in [0, 1, 1.9, 3, 40, NaN, null, "2"]) {
                for each (var fractal:Boolean in [false, true]) {
                    noise("octaves " + describe(octaves) + ", fractal " + fractal, 3, 5, octaves, 10, false, fractal, 7, false, null);
                }
            }
            for each (octaves in [2, 20, 40]) {
                noise("octaves " + octaves + ", stitch true", 3, 5, octaves, 10, true, true, 7, false, null);
            }
        }

        private static function testSeeds():void {
            for each (var seed:* in [0, 1, -1, 1.9, 2147483646, 0x7FFFFFFF, -0x7FFFFFFF, -0x80000000, 0x80000000, 0xFFFFFFFF, 0x100000001, NaN]) {
                noise("seed " + seed, 3, 5, 1, seed, false, true, 7, false, null);
            }
        }

        private static function testChannels():void {
            for each (var channels:* in [0, 1, 8, 15, 16, 0x101, -1, NaN]) {
                for each (var grayScale:Boolean in [false, true]) {
                    noise("channels " + channels + ", grayScale " + grayScale, 3, 5, 1, 10, false, true, channels, grayScale, null);
                }
            }

            for each (channels in [0, 7, 8, 15]) {
                for each (grayScale in [false, true]) {
                    noise("opaque, channels " + channels + ", grayScale " + grayScale, 3, 5, 1, 10, false, true, channels, grayScale, null, false);
                }
            }

            trace("// default arguments");
            var bitmapData:BitmapData = create();
            bitmapData.perlinNoise(3, 5, 1, 10, false, true);
            dump(bitmapData);
        }

        private static function testDisposed():void {
            trace("// disposed");
            var bitmapData:BitmapData = create();
            bitmapData.dispose();
            try {
                bitmapData.perlinNoise(3, 5, 1, 10, false, true);
                trace("No error");
            } catch (e:Error) {
                trace(Object(e).constructor);
                trace(e.getStackTrace());
            }
        }

        private static function noise(label:String, baseX:*, baseY:*, octaves:*, seed:*, stitch:Boolean, fractal:Boolean, channels:*, grayScale:Boolean, offsets:Array, transparent:Boolean = true, height:int = 3):void {
            trace("// " + label);
            var bitmapData:BitmapData = create(transparent, height);
            try {
                bitmapData.perlinNoise(baseX, baseY, octaves, seed, stitch, fractal, channels, grayScale, offsets);
            } catch (e:Error) {
                trace(Object(e).constructor);
                trace(e.getStackTrace());
            }
            dump(bitmapData);
        }

        private static function create(transparent:Boolean = true, height:int = 3):BitmapData {
            return new BitmapData(4, height, transparent, 0x80123456);
        }

        private static function describe(value:*):String {
            return value is String ? "\"" + value + "\"" : String(value);
        }

        private static function dump(bitmapData:BitmapData):void {
            for (var y:int = 0; y < bitmapData.height; y++) {
                var line:String = " ";
                for (var x:int = 0; x < bitmapData.width; x++) {
                    line += " " + bitmapData.getPixel32(x, y).toString(16);
                }
                trace(line);
            }
        }
    }
}
