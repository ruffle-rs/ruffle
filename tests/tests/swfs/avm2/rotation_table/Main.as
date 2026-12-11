// How rotation, scaleX and scaleY build a display object's matrix: the terms transform.matrix
// reports, times 65536.
package {
    import flash.display.DisplayObject;
    import flash.display.MovieClip;
    import flash.display.Sprite;
    import flash.geom.Matrix;

    public dynamic class Main extends MovieClip {
        public function Main() {
            var h:Sprite = new Sprite();
            addChild(h);
            var i:int, j:int, k:int;
            // 0 to 89.95 degrees in steps of 0.05, then 33.25 to 33.5 in steps of 0.01
            for (k = 0; k < 91; k++) {
                var line:String = "";
                var n:int = k < 90 ? 20 : 25;
                for (j = 0; j < n; j++) {
                    var deg:Number = k < 90 ? (k * 20 + j) / 20 : (3325 + j) / 100;
                    h.rotation = deg;
                    var m:Matrix = h.transform.matrix;
                    line += (j ? ", " : "") + deg + ": " + m.a * 65536 + " " + m.b * 65536;
                }
                trace("rotation, then cos and sin times 65536: " + line);
            }

            var odd:Array = [-0.1, -33.4, 393.4, 1000000.3, 1e15, NaN, Infinity];
            for (i = 0; i < odd.length; i++) {
                reset(h);
                h.rotation = 10;
                h.rotation = odd[i];
                trace("rotation set to " + odd[i] + " (after 10): " + terms(h) + "; " + readback(h));
            }
            var scales:Array = [[0.63, 1.5], [-0.05, 1], [-0.63, -1.5], [0.00001, 1], [100000, 1]];
            for (i = 0; i < scales.length; i++) {
                reset(h);
                h.rotation = 33.4;
                h.scaleX = scales[i][0];
                h.scaleY = scales[i][1];
                trace("rotation 33.4, then scaleX " + scales[i][0] + " and scaleY " + scales[i][1] + ": " + terms(h) + "; " + readback(h));
            }

            var placed:DisplayObject = getChildByName("placed_x");
            trace("square placed rotated (a 54775, b 35981, c -35981, d 54775): " + terms(placed));
            placed.scaleX = 1;
            trace("then scaleX set to 1: " + terms(placed));
            var skewed:DisplayObject = getChildByName("skew_r");
            trace("square placed skewed (a 65536, b 0, c 32768, d 65536): " + terms(skewed) + "; " + readback(skewed));
            skewed.rotation = 30;
            trace("then rotation set to 30: " + terms(skewed) + "; " + readback(skewed));
            reset(h);
            h.transform.matrix = new Matrix(1, 0, 0.5, 1, 0, 0);
            h.rotation = 30;
            trace("transform.matrix skewed (c 0.5), then rotation 30: " + terms(h) + "; " + readback(h));
        }

        private function reset(o:DisplayObject):void {
            o.scaleX = 1;
            o.scaleY = 1;
            o.rotation = 0;
        }

        private function terms(o:DisplayObject):String {
            var m:Matrix = o.transform.matrix;
            return "a " + m.a * 65536 + " b " + m.b * 65536 + " c " + m.c * 65536 + " d " + m.d * 65536;
        }

        private function readback(o:DisplayObject):String {
            return "rotation reads " + o.rotation + ", scaleX " + o.scaleX + ", scaleY " + o.scaleY;
        }
    }
}
