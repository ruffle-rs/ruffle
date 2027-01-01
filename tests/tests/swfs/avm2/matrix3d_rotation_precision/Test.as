package {
    import flash.display.Sprite;
    import flash.geom.Matrix3D;
    import flash.geom.Vector3D;

    // Checks the results of Matrix3D.appendRotation and prependRotation, with
    // and without a pivot point and a starting matrix, with:
    // - angles where the ways of converting degrees to radians differ
    // - axes that aren't normalized, are zero, overflow or underflow at f32
    //   precision, or aren't finite
    // - non-finite angles
    // - random rotations
    // - zero pivots
    // - special values in each cell of the starting matrix and in the pivot
    // - signed zeros in the results
    public class Test extends Sprite {
        private var seed:Number = 12345;

        public function Test() {
            var i:int;

            // Angles where the ways of converting degrees to radians differ.
            var angles:Array = [90, 180, -270, 360, 45, 80819.99940369901, -52919.82900978229, 27179.99961441444, 1e20, 1e-300];
            for (i = 0; i < angles.length; i++) {
                testAll(angles[i], new Vector3D(0, 0, 1));
            }

            // Axes that aren't normalized, are zero, overflow or underflow at f32 precision, or aren't finite.
            var axes:Array = [
                new Vector3D(0, 3, 4), new Vector3D(1, 1, 1), new Vector3D(0, 0, 0), new Vector3D(-0, -0, 0),
                new Vector3D(1e-23, 0, 0), new Vector3D(1e-20, 1e-20, 1e-20), new Vector3D(1e20, 1e20, 1e20),
                new Vector3D(1e39, 0, 0), new Vector3D(NaN, 0, 1), new Vector3D(Infinity, 0, 0), new Vector3D(-Infinity, 0, 0)
            ];
            for (i = 0; i < axes.length; i++) {
                testAll(33.3, axes[i]);
            }

            testAll(NaN, new Vector3D(1, 0, 0));
            testAll(Infinity, new Vector3D(1, 0, 0));
            testAll(-Infinity, new Vector3D(1, 0, 0));

            for (i = 0; i < 25; i++) {
                var scale:Number = random() < 0.5 ? 1 : uniform(0.001, 1000);
                var axis:Vector3D = new Vector3D(scale * uniform(-1, 1), scale * uniform(-1, 1), scale * uniform(-1, 1));
                testAll(uniform(-720, 720), axis);
            }

            // The traces below print each cell separately, as rawData traces
            // -0 as 0.
            trace("// Zero pivots");
            for each (var degrees:Number in [1e20, 80819.99940369901, 9074520.00567305, 6445169.970708418, 5671170.091217472]) {
                for each (var zeroPivot:Vector3D in [null, new Vector3D(0, 0, 0), new Vector3D(1, 2, 3)]) {
                    signedZeros("append", degrees, Vector3D.Z_AXIS, zeroPivot, null);
                    signedZeros("prepend", degrees, Vector3D.Z_AXIS, zeroPivot, null);
                }
            }

            trace("// Special values in the starting matrix");
            for each (var special:Number in [NaN, Infinity, -Infinity, 1e30]) {
                for (var cell:int = 0; cell < 16; cell++) {
                    var raw:Vector.<Number> = new <Number>[1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
                    raw[cell] = special;
                    trace("m" + cell + "=" + special);
                    for each (var cellPivot:Vector3D in [null, new Vector3D(5, 7, 0)]) {
                        signedZeros("append", 30, Vector3D.Z_AXIS, cellPivot, raw);
                        signedZeros("prepend", 30, Vector3D.Z_AXIS, cellPivot, raw);
                    }
                }
            }

            trace("// Special values in the pivot");
            var pivots:Array = [
                new Vector3D(16777217, 0, 0), new Vector3D(1e39, 0, 0), new Vector3D(Infinity, 0, 0), new Vector3D(-Infinity, 0, 0), new Vector3D(NaN, 0, 0),
                new Vector3D(1e-46, 1, 0), new Vector3D(-0, -0, -0), new Vector3D(1e20, 1e20, 0)
            ];
            for each (var specialPivot:Vector3D in pivots) {
                for each (degrees in [90, 30]) {
                    signedZeros("append", degrees, Vector3D.Z_AXIS, specialPivot, null);
                    signedZeros("prepend", degrees, Vector3D.Z_AXIS, specialPivot, null);
                }
            }

            trace("// Signed zeros");
            for each (var zeroAxis:Vector3D in [Vector3D.X_AXIS, new Vector3D(0, 0, -1), new Vector3D(-0, -0, -0)]) {
                for each (degrees in [-0, 0, 180, -180, 90]) {
                    signedZeros("append", degrees, zeroAxis, null, null);
                    signedZeros("prepend", degrees, zeroAxis, null, null);
                    signedZeros("append", degrees, zeroAxis, new Vector3D(1, -2, 3), null);
                }
            }
            trace("Done");
        }

        private function testAll(degrees:Number, axis:Vector3D):void {
            var start:Vector.<Number> = new Vector.<Number>();
            for (var i:int = 0; i < 16; i++) {
                start.push(uniform(-4, 4));
            }
            var pivot:Vector3D = new Vector3D(uniform(-100, 100), uniform(-100, 100), uniform(-100, 100));

            trace("degrees " + degrees + ", axis " + axis + ", pivot " + pivot);
            test("append", degrees, axis, null, null);
            test("append", degrees, axis, pivot, null);
            test("append", degrees, axis, pivot, start);
            test("prepend", degrees, axis, null, start);
            test("prepend", degrees, axis, pivot, null);
            test("prepend", degrees, axis, pivot, start);
        }

        private function test(method:String, degrees:Number, axis:Vector3D, pivot:Vector3D, start:Vector.<Number>):void {
            var matrix:Matrix3D = start == null ? new Matrix3D() : new Matrix3D(start);
            if (method == "append") {
                matrix.appendRotation(degrees, axis, pivot);
            } else {
                matrix.prependRotation(degrees, axis, pivot);
            }
            trace("  " + method + (pivot == null ? "" : " pivot") + (start == null ? "" : " start") + ": " + matrix.rawData);
        }

        private function signedZeros(method:String, degrees:Number, axis:Vector3D, pivot:Vector3D, start:Vector.<Number>):void {
            var matrix:Matrix3D = start == null ? new Matrix3D() : new Matrix3D(start);
            if (method == "append") {
                matrix.appendRotation(degrees, axis, pivot);
            } else {
                matrix.prependRotation(degrees, axis, pivot);
            }
            var cells:Array = [];
            for each (var value:Number in matrix.rawData) {
                cells.push(format(value));
            }
            var label:String = method + " " + format(degrees) + ", axis " + format(axis.x) + "," + format(axis.y) + "," + format(axis.z);
            if (pivot != null) {
                label += ", pivot " + format(pivot.x) + "," + format(pivot.y) + "," + format(pivot.z);
            }
            trace("  " + label + (start == null ? "" : " start") + ": " + cells.join(","));
        }

        private static function format(v:Number):String {
            return v == 0 && 1 / v < 0 ? "-0" : String(v);
        }

        private function random():Number {
            seed = (seed * 16807) % 2147483647;
            return seed / 2147483647;
        }

        private function uniform(min:Number, max:Number):Number {
            return min + (max - min) * random();
        }
    }
}
