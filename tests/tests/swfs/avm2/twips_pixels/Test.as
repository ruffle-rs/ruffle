package {
    import flash.display.*;
    import flash.utils.*;
    import flash.geom.*;

    [SWF(width="500", height="500")]
    public class Test extends MovieClip {
        public function Test() {
            super();

            testPixelsToTwipsToPixels_2D();
            trace("");

            //// FIXME: 3D support
            // testPixelsToTwipsToPixels_3D();
            // trace("");
        }

        private function testPixelsToTwipsToPixels_2D() : void {
            var s: Sprite = new Sprite();

            trace("// 2D: Pixels -> Twips -> Pixels");

            trace("// 2D x: float");
            genValuesFloat(function (x:Number): void {
                s.x = x;
                trace(x + " -> " + s.x);
            });
            trace("");

            trace("// 2D x: double");
            genValuesDouble(function (x:Number): void {
                s.x = x;
                trace(x + " -> " + s.x);
            });
            trace("");

            trace("// 2D y: float");
            genValuesFloat(function (y:Number): void {
                s.y = y;
                trace(y + " -> " + s.y);
            });
            trace("");

            trace("// 2D y: double");
            genValuesDouble(function (y:Number): void {
                s.y = y;
                trace(y + " -> " + s.y);
            });
            trace("");
        }

        private function testPixelsToTwipsToPixels_3D() : void {
            var s: Sprite = new Sprite();
            s.z = 0;

            trace("// 3D: Pixels -> Twips -> Pixels");

            trace("// 3D x: float");
            genValuesFloat(function (x:Number): void {
                s.x = x;
                trace(x + " -> " + s.x);
            })
            trace("");

            trace("// 3D x: double");
            genValuesDouble(function (x:Number): void {
                s.x = x;
                trace(x + " -> " + s.x);
            })
            trace("");

            trace("// 3D y: float");
            genValuesDouble(function (y:Number): void {
                s.y = y;
                trace(y + " -> " + s.y);
            })
            trace("");

            trace("// 3D y: double");
            genValuesFloat(function (y:Number): void {
                s.y = y;
                trace(y + " -> " + s.y);
            })
            trace("");
        }

        private function genValuesDouble(f: *): void {
            f(unhex("8000000000000000").readDouble()) // -0
            f(unhex("0000000000000000").readDouble()) // +0
            f(unhex("8000000000000001").readDouble()) // biggest negative
            f(unhex("0000000000000001").readDouble()) // smallest positive
            f(unhex("FFF0000000000000").readDouble()) // -Infinity
            f(unhex("7FF0000000000000").readDouble()) // +Infinity
            f(unhex("FFF0000000000001").readDouble()) // -NaN
            f(unhex("7FF0000000000001").readDouble()) // +NaN

            f(unhex("BFF0000000000000").readDouble()) // -1.0
            f(unhex("3FF0000000000000").readDouble()) // +1.0
            f(unhex("BFF0000000000001").readDouble()) // -1.0-eps
            f(unhex("3FF0000000000001").readDouble()) // +1.0+eps
            f(unhex("BFEFFFFFFFFFFFFF").readDouble()) // -1.0+eps
            f(unhex("3FEFFFFFFFFFFFFF").readDouble()) // +1.0-eps

            f(unhex("BFF8000000000000").readDouble()) // -1.5
            f(unhex("3FF8000000000000").readDouble()) // +1.5
            f(unhex("BFF8000000000001").readDouble()) // -1.5-eps
            f(unhex("3FF8000000000001").readDouble()) // +1.5+eps
            f(unhex("BFF7FFFFFFFFFFFF").readDouble()) // -1.5+eps
            f(unhex("3FF7FFFFFFFFFFFF").readDouble()) // +1.5-eps

            f(unhex("C000000000000000").readDouble()) // -2.0
            f(unhex("4000000000000000").readDouble()) // +2.0
            f(unhex("C000000000000001").readDouble()) // -2.0-eps
            f(unhex("4000000000000001").readDouble()) // +2.0+eps
            f(unhex("BFFFFFFFFFFFFFFF").readDouble()) // -2.0+eps
            f(unhex("3FFFFFFFFFFFFFFF").readDouble()) // +2.0-eps

            f(unhex("BFE0000000000000").readDouble()) // -0.5
            f(unhex("3FE0000000000000").readDouble()) // +0.5
            f(unhex("BFDFFFFFFFFFFFFF").readDouble()) // -0.5+eps
            f(unhex("3FDFFFFFFFFFFFFF").readDouble()) // +0.5-eps

            f(unhex("BFD5555555555555").readDouble()) // -0.333..
            f(unhex("3FD5555555555555").readDouble()) // +0.333..

            f(461168601842738790.4); // ~= (1<<63) / 20

            return;
        }

        private function genValuesFloat(f: *): void {
            f(unhex("80000000").readFloat()) // -0
            f(unhex("00000000").readFloat()) // +0
            f(unhex("80000001").readFloat()) // biggest negative
            f(unhex("00000001").readFloat()) // smallest positive
            f(unhex("FF800000").readFloat()) // -Infinity
            f(unhex("7F800000").readFloat()) // +Infinity
            f(unhex("FF800001").readFloat()) // -NaN
            f(unhex("7F800001").readFloat()) // +NaN

            f(unhex("BF800000").readFloat()) // -1.0
            f(unhex("3F800000").readFloat()) // +1.0
            f(unhex("BF800001").readFloat()) // -1.0-eps
            f(unhex("3F800001").readFloat()) // +1.0+eps
            f(unhex("BF7FFFFF").readFloat()) // -1.0+eps
            f(unhex("3F7FFFFF").readFloat()) // +1.0-eps

            f(unhex("BFC00000").readFloat()) // -1.5
            f(unhex("3FC00000").readFloat()) // +1.5
            f(unhex("BFC00001").readFloat()) // -1.5-eps
            f(unhex("3FC00001").readFloat()) // +1.5+eps
            f(unhex("BFBFFFFF").readFloat()) // -1.5+eps
            f(unhex("3FBFFFFF").readFloat()) // +1.5-eps

            f(unhex("C0000000").readFloat()) // -2.0
            f(unhex("40000000").readFloat()) // +2.0
            f(unhex("C0000001").readFloat()) // -2.0-eps
            f(unhex("40000001").readFloat()) // +2.0+eps
            f(unhex("BFFFFFFF").readFloat()) // -2.0+eps
            f(unhex("3FFFFFFF").readFloat()) // +2.0-eps

            f(unhex("BF000000").readFloat()) // -0.5
            f(unhex("3F000000").readFloat()) // +0.5
            f(unhex("BEFFFFFF").readFloat()) // -0.5+eps
            f(unhex("3EFFFFFF").readFloat()) // +0.5-eps

            f(unhex("BEAAAAAB").readFloat()) // -0.333..
            f(unhex("3EAAAAAB").readFloat()) // +0.333..

            f(65535);
            f(65536);

            f(1073741823);   // A value from from_gnash/misc-swfc.all/matrix_accuracy_test1
            f(1073741568);   // A value from from_gnash/misc-swfc.all/matrix_accuracy_test1
            f(107374182.38); // (1<<31 - 0.4) / 20
            f(1e18);
            f(-1e18);

            return;
        }

        private function unhex(hex: String): ByteArray {
            var res: ByteArray = new ByteArray();

            for (var i:int=0; i+1 < hex.length; i+=2) {
                var h: String = "";
                h += hex.charAt(i);
                h += hex.charAt(i+1);
                res.writeByte(parseInt(h, 16));
            }

            res.position = 0;
            return res;
        }

    }
}
