package {
    import flash.display.Sprite;
    import flash.geom.Matrix;

    public class Test extends Sprite {
        public function Test() {
            trace("// rotation NaN after assigning a mirrored matrix");
            for each (var m:Array in [[-1, 0, 0, 1], [1, 0, 0, -1], [-2, 0, 0, 3]]) {
                var s:Sprite = new Sprite();
                s.transform.matrix = new Matrix(m[0], m[1], m[2], m[3]);
                s.rotation = NaN;
                trace(m + " -> " + entries(s));
            }
            trace("// Done");
        }

        private function entries(s:Sprite):String {
            var m:Matrix = s.transform.matrix;
            return (m.a * 65536) + " " + (m.b * 65536) + " " + (m.c * 65536) + " " + (m.d * 65536);
        }
    }
}
