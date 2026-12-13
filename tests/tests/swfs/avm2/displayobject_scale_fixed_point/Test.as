package {
    import flash.display.Sprite;
    import flash.geom.Matrix;

    public class Test extends Sprite {
        public function Test() {
            testScaleX();
            testScaleY();
            testRotationThenScale();
            testQuarterTurnThenLargeScaleY();
            testHalfTurnThenLargeScale();
            testScaleAfterAssignedMatrix();
            testSameScale();
            testFlippedMatrix();
            testScaleAfterReadAndAssign();
            testWidthAndHeight();
            testNegativeZero();
            trace("// Done");
        }

        private function testScaleX():void {
            trace("// scaleX");
            var scales:Array = [0.3, 0.33, 0.777, 1.7, 2.6, 0.00375, 0.00625, 0.00875, 0.01125, -0.05, -0.3,
                0.000001, -0.00001, 1e-10, 1 / 65536 - Math.pow(2, -69), -(1 / 65536 - Math.pow(2, -69)),
                32768, 32769, 40000, 65536, 1e10, -32769, -1e10, Infinity, -Infinity];
            for each (var v:Number in scales) {
                var s:Sprite = new Sprite();
                s.scaleX = v;
                trace(v + " -> " + entries(s) + " scaleX " + s.scaleX);
            }
        }

        private function testScaleY():void {
            trace("// scaleY");
            for each (var v:Number in [0.3, 2.6, -0.05, 32768, 1 / 65536 - Math.pow(2, -69), -Infinity]) {
                var s:Sprite = new Sprite();
                s.scaleY = v;
                trace(v + " -> " + entries(s) + " scaleY " + s.scaleY);
            }
        }

        private function testRotationThenScale():void {
            trace("// rotation, then scale");
            var scales:Array = [
                {scaleX: 2.5, scaleY: 2}, {scaleX: 0.3, scaleY: 0.3}, {scaleX: -1.5, scaleY: 0.75},
                {scaleX: 0.33, scaleY: 7.77}, {scaleX: 32767, scaleY: 1}, {scaleX: Infinity, scaleY: 1},
                {scaleX: NaN, scaleY: 2}, {scaleX: 0.777, scaleY: 0.777}, {scaleX: -0.777, scaleY: -0.777}];
            for each (var scale:Object in scales) {
                var s:Sprite = new Sprite();
                s.rotation = 30;
                s.scaleX = scale.scaleX;
                trace("30, scaleX " + scale.scaleX + " -> " + entries(s));
                s.scaleY = scale.scaleY;
                trace("30, scaleY " + scale.scaleY + " -> " + entries(s));
            }
        }

        private function testQuarterTurnThenLargeScaleY():void {
            trace("// rotation 90 and -90, then a scaleY too large for 16.16");
            for each (var v:Number in [Infinity, -Infinity, 32768, -1e10]) {
                for each (var r:Number in [90, -90]) {
                    var s:Sprite = new Sprite();
                    s.rotation = r;
                    s.scaleY = v;
                    trace("rotation " + r + ", " + v + " -> " + entries(s));
                }
            }
        }

        private function testHalfTurnThenLargeScale():void {
            trace("// rotation 180, then a scale too large for 16.16");
            var s:Sprite = new Sprite();
            s.rotation = 180;
            s.scaleX = Infinity;
            trace("scaleX -> " + entries(s));
            s.scaleY = Infinity;
            trace("scaleY -> " + entries(s));
        }

        private function testScaleAfterAssignedMatrix():void {
            trace("// scale after assigning a matrix");
            var s:Sprite = assigned(0.3, 0, 0, 0.3);
            s.scaleX = 0.7;
            trace("scaleX -> " + entries(s));
            s = assigned(0.3, 0, 0, 0.3);
            s.scaleY = 0.5;
            trace("scaleY -> " + entries(s));
        }

        private function testSameScale():void {
            trace("// setting the scale it already has");
            var s:Sprite = assigned(0.3, 0, 0, 0.3);
            s.scaleX = s.scaleX;
            s.scaleY = s.scaleY;
            trace("unscaled -> " + entries(s));
        }

        private function testFlippedMatrix():void {
            trace("// flipped matrix, then scale");
            var s:Sprite = assigned(-1, 0, 0, 1);
            s.scaleY = 2;
            trace("flipped, scaleY 2 -> " + entries(s));
        }

        private function testScaleAfterReadAndAssign():void {
            trace("// scale after reading it and assigning a matrix");
            var s:Sprite = new Sprite();
            var v:Number = s.scaleX;
            s.transform.matrix = new Matrix(0.5, 0, 0, 1);
            s.scaleX = 1;
            trace("scaleX 1 -> " + entries(s));
        }

        private function testWidthAndHeight():void {
            trace("// width and height");
            var s:Sprite = new Sprite();
            s.graphics.beginFill(0);
            s.graphics.drawRect(0, 0, 100, 100);
            s.width = 33;
            s.height = 77.7;
            trace(entries(s) + " scaleX " + s.scaleX + " scaleY " + s.scaleY);
        }

        private function testNegativeZero():void {
            trace("// -0 after 0");
            var s:Sprite = new Sprite();
            s.scaleX = 0;
            s.scaleX = -0;
            trace("scaleX " + (1 / s.scaleX) + " -> " + entries(s));
            s = new Sprite();
            s.scaleY = 0;
            s.scaleY = -0;
            trace("scaleY " + (1 / s.scaleY) + " -> " + entries(s));
        }

        private function assigned(a:Number, b:Number, c:Number, d:Number):Sprite {
            var s:Sprite = new Sprite();
            s.transform.matrix = new Matrix(a, b, c, d);
            return s;
        }

        private function entries(s:Sprite):String {
            var m:Matrix = s.transform.matrix;
            return (m.a * 65536) + " " + (m.b * 65536) + " " + (m.c * 65536) + " " + (m.d * 65536);
        }
    }
}
