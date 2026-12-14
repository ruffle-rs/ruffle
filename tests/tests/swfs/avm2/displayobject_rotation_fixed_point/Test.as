package {
    import flash.display.Sprite;
    import flash.geom.Matrix;

    public class Test extends Sprite {
        public function Test() {
            testQuarterDegreeSteps();
            testBetweenQuarterDegreeSteps();
            testFixedPointAngles();
            testFixedPointAnglesNear30();
            testFixedPointAnglesNear90();
            testQuarterTurns();
            testNegativeBetweenFixedPointSteps();
            testOneStepFromFixedPointStep();
            testNearFixedPointLimit();
            testScalesOfOneHalf();
            testScaleThenRotation();
            testRotationThenScale();
            testLargeRotationReadBackAndScaled();
            testLargeScaleYThenQuarterTurn();
            testNaNAfterRealRotation();
            testRotationAfterAssignedMatrix();
            testRotationPlusSkewPastLimit();
            testNegativeZero();
            testReadBack();
            trace("// Done");
        }

        private function testQuarterDegreeSteps():void {
            trace("// rotation, multiples of 0.25 deg");
            for each (var v:Number in [0.25, 30, 45, 137.25, -137.25, 225.25, 314.75, 377]) {
                rotated(v);
            }
        }

        private function testBetweenQuarterDegreeSteps():void {
            trace("// rotation, between multiples of 0.25 deg");
            for each (var v:Number in [0.00001, 0.1, 0.3, 137.3]) {
                rotated(v);
            }
        }

        private function testFixedPointAngles():void {
            trace("// rotation, in 1/65536 deg");
            for each (var i:int in [1833658, 4561171, 5636579, 82571]) {
                rotated(i / 65536);
                rotated(-i / 65536);
            }
        }

        private function testFixedPointAnglesNear30():void {
            trace("// rotation, in 1/65536 deg, near 30, 150 and -30 deg");
            for each (var i:int in [1980521, 9815959, -1980521]) {
                rotated(i / 65536);
            }
        }

        private function testFixedPointAnglesNear90():void {
            trace("// rotation, in 1/65536 deg, near 90 and 0 deg");
            for each (var i:int in [5894867, 5901613, 3373]) {
                rotated(i / 65536);
            }
        }

        private function testQuarterTurns():void {
            trace("// rotation, quarter turns and 1/65536 deg either side of 90");
            for each (var v:Number in [90 - 1 / 65536, 90, 90 + 1 / 65536, -90, 180]) {
                rotated(v);
            }
        }

        private function testNegativeBetweenFixedPointSteps():void {
            trace("// rotation, negative and between 1/65536 deg steps");
            for each (var v:Number in [-0.9027, -15.9477, -177.531]) {
                rotated(v);
            }
        }

        private function testOneStepFromFixedPointStep():void {
            trace("// rotation, at and one f64 step either side of a 1/65536 deg step");
            for each (var v:Number in [10, 9.999999999999998, 10.000000000000002, 122.99999999999999, 123.00000000000001,
                -19.999999999999996, -20.000000000000004]) {
                rotated(v);
            }
        }

        private function testNearFixedPointLimit():void {
            trace("// rotation, at and past +-32768 deg");
            for each (var v:Number in [32768 - 1 / 65536, 32768, -32768 - 1 / 65536, -1e10, Infinity, -Infinity]) {
                rotated(v);
            }
        }

        private function testScalesOfOneHalf():void {
            trace("// scale 0.5 and 1/65536 either side, then rotation 0.1 and -0.1");
            var cases:Array = [[0.5, 0.5, 0.1], [0.5, 0.5, -0.1], [0.5 - 1 / 65536, 0.5 + 1 / 65536, 0.1]];
            for each (var c:Array in cases) {
                var s:Sprite = new Sprite();
                s.scaleX = c[0];
                s.scaleY = c[1];
                s.rotation = c[2];
                trace(c[0] + " x " + c[1] + ", " + c[2] + " -> " + entries(s));
            }
        }

        private function testScaleThenRotation():void {
            trace("// scale, then rotation");
            var scales:Array = [
                {scaleX: 0.33, scaleY: 7.77}, {scaleX: -1.5, scaleY: 0.75}, {scaleX: 32767, scaleY: 1},
                {scaleX: Infinity, scaleY: 1}, {scaleX: NaN, scaleY: 2}];
            for each (var scale:Object in scales) {
                for each (var v:Number in [0.01, 137.3, -20]) {
                    var s:Sprite = new Sprite();
                    s.scaleX = scale.scaleX;
                    s.scaleY = scale.scaleY;
                    s.rotation = v;
                    trace(scale.scaleX + " x " + scale.scaleY + ", " + v + " -> " + entries(s));
                }
            }
        }

        private function testRotationThenScale():void {
            trace("// rotation, then scale");
            var cases:Array = [[137.3, 2.5, 0.3], [-20, -1.5, 1], [0.1, 0.5, 0.5]];
            for each (var c:Array in cases) {
                var s:Sprite = new Sprite();
                s.rotation = c[0];
                s.scaleX = c[1];
                s.scaleY = c[2];
                trace(c[0] + ", then " + c[1] + " x " + c[2] + " -> " + entries(s));
            }
        }

        private function testLargeRotationReadBackAndScaled():void {
            trace("// rotation too large for 16.16, read back and then scaled");
            var s:Sprite = new Sprite();
            s.rotation = 32768.3;
            s.scaleX = 2;
            trace("32768.3, scaleX 2 -> " + entries(s) + " rotation " + s.rotation);
            s.rotation = s.rotation;
            trace("32768.3, rotation as read -> " + entries(s));
        }

        private function testLargeScaleYThenQuarterTurn():void {
            trace("// scaleY too large for 16.16, then rotation 90 and -90");
            for each (var r:Number in [90, -90]) {
                var s:Sprite = new Sprite();
                s.scaleY = 32768;
                s.rotation = r;
                trace("32768, rotation " + r + " -> " + entries(s));
            }
        }

        private function testNaNAfterRealRotation():void {
            trace("// NaN rotation after a real one");
            var s:Sprite = new Sprite();
            s.scaleX = 2;
            s.scaleY = 3;
            s.rotation = 30;
            s.rotation = NaN;
            trace(entries(s) + " rotation " + s.rotation);
        }

        private function testRotationAfterAssignedMatrix():void {
            trace("// rotation after assigning a matrix");
            var s:Sprite = assigned(0.3, 0, 0, 0.3);
            s.rotation = 10;
            trace("rotation 10 -> " + entries(s));
            s = assigned(0.3, 0, 0, 0.3);
            s.rotation = s.rotation;
            trace("rotation as read -> " + entries(s));
            s = assigned(0.3, 0, 0, 0.3);
            s.rotation = 360;
            trace("rotation 360 -> " + entries(s));
        }

        private function testRotationPlusSkewPastLimit():void {
            trace("// rotation plus skew past +-32768 deg");
            for each (var m:Array in [[1, 0, -1, 0], [1, 0, 1, 0]]) {
                for each (var v:Number in [32767.5, -32767.5, 32700]) {
                    var s:Sprite = assigned(m[0], m[1], m[2], m[3]);
                    s.rotation = v;
                    trace(m + ", rotation " + v + " -> " + entries(s));
                }
            }
        }

        private function testNegativeZero():void {
            trace("// rotation 10, then 0, then -0");
            var s:Sprite = new Sprite();
            s.rotation = 10;
            s.rotation = 0;
            s.rotation = -0;
            trace("1 / rotation " + (1 / s.rotation) + " -> " + entries(s));
        }

        private function testReadBack():void {
            trace("// rotation read back, at, past and one step either side of +-180 deg");
            for each (var v:Number in [180, -180, 180.00000000000003, -180.00000000000003, 540, -270, -540]) {
                var s:Sprite = new Sprite();
                s.rotation = v;
                trace(v + " -> " + s.rotation);
            }
        }

        private function rotated(rotation:Number):void {
            var s:Sprite = new Sprite();
            s.rotation = rotation;
            trace(rotation + " -> " + entries(s));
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
