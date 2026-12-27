package {
    import flash.display.Sprite;
    import flash.geom.Matrix3D;
    import flash.geom.Orientation3D;
    import flash.geom.Vector3D;

    // Tests Matrix3D.decompose with every orientation style.
    //
    // The matrices are: all rotations that map axes onto axes (24 of them)
    // and their mirrored versions, rotations by other angles around various
    // axes, rotations combined with scales, and matrices that aren't a
    // product of a translation, a rotation and a scale (e.g. skewed ones, or
    // ones with elements that aren't finite).
    //
    // Euler angles only consist of x, y and z, so their w isn't traced.
    // Decomposing a singular matrix has no unique result, so only the number
    // of the returned vectors is traced for them.
    public class Test extends Sprite {
        private static const STYLES:Array = [
            Orientation3D.EULER_ANGLES, Orientation3D.AXIS_ANGLE, Orientation3D.QUATERNION
        ];

        public function Test() {
            testAxisPermutations();
            testRotations();
            testScales();
            testOtherMatrices();
            testSingularMatrices();
            testDefaultStyle();
            trace("// Done");
        }

        // Rows of these matrices are unit vectors, each along a different
        // axis, in every order and with every combination of signs.
        private static function testAxisPermutations():void {
            var permutations:Array = [
                [0, 1, 2], [1, 2, 0], [2, 0, 1], [0, 2, 1], [1, 0, 2], [2, 1, 0]
            ];
            for each (var permutation:Array in permutations) {
                for (var signs:int = 0; signs < 8; signs++) {
                    var elements:Array = [0, 0, 0, 0, 0, 0, 0, 0, 0];
                    for (var row:int = 0; row < 3; row++) {
                        elements[row * 3 + permutation[row]] = signs & (1 << row) ? -1 : 1;
                    }
                    decompose("axes " + elements, matrix(elements));
                }
            }
        }

        private static function testRotations():void {
            var axes:Array = [
                new Vector3D(1, 0, 0), new Vector3D(0, 1, 0), new Vector3D(0, 0, 1),
                new Vector3D(1, 1, 1), new Vector3D(-1, 2, 3), new Vector3D(3, -1, 2),
                new Vector3D(2, 3, -1)
            ];
            for each (var axis:Vector3D in axes) {
                for each (var angle:Number in [30, 100, 150, 200, -45]) {
                    var m:Matrix3D = new Matrix3D();
                    m.appendRotation(angle, axis);
                    decompose("rotation by " + angle + " around " + axis, m);
                }
            }
        }

        private static function testScales():void {
            var scales:Array = [
                [2, 3, 4], [0.5, 0.25, 0.125], [-2, 3, 4], [2, -3, 4], [2, 3, -4],
                [-2, -3, 4], [-2, -3, -4]
            ];
            for each (var scale:Array in scales) {
                for each (var angle:Number in [0, 150]) {
                    var m:Matrix3D = new Matrix3D(Vector.<Number>([
                        scale[0], 0, 0, 0,
                        0, scale[1], 0, 0,
                        0, 0, scale[2], 0,
                        0, 0, 0, 1
                    ]));
                    m.appendRotation(angle, new Vector3D(1, 1, 1));
                    m.appendTranslation(10, -20, 30);
                    decompose("scale " + scale + ", rotation by " + angle, m);
                }
            }
        }

        private static function testOtherMatrices():void {
            decompose("skewed x", matrix([1, 0, 0, 1, 1, 0, 0, 0, 1]));
            decompose("skewed y", matrix([1, 1, 0, 0, 1, 0, 0, 0, 1]));
            decompose("skewed z", matrix([1, 0, 0, 0, 1, 0, 1, 1, 1]));
            decompose("skewed and mirrored", matrix([1, 2, 0, 0, 1, 3, 4, 0, -1]));
            decompose("NaN", matrix([NaN, 0, 0, 0, 1, 0, 0, 0, 1]));
            decompose("Infinity", matrix([1, 0, 0, 0, Infinity, 0, 0, 0, 1]));
            decompose("last column", new Matrix3D(Vector.<Number>([
                1, 0, 0, 5,
                0, 1, 0, 6,
                0, 0, 1, 7,
                1, 2, 3, 2
            ])));
            decompose("last element is zero", new Matrix3D(Vector.<Number>([
                1, 0, 0, 0,
                0, 1, 0, 0,
                0, 0, 1, 0,
                1, 2, 3, 0
            ])));
        }

        private static function testSingularMatrices():void {
            var matrices:Array = [
                [0, 0, 0, 0, 1, 0, 0, 0, 1], [1, 0, 0, 0, 0, 0, 0, 0, 1],
                [1, 0, 0, 0, 1, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0, 0, 0, 0],
                [1, 1, 1, 1, 1, 1, 1, 1, 1], [1, 2, 3, 4, 5, 6, 7, 8, 9]
            ];
            for each (var elements:Array in matrices) {
                trace("// singular " + elements);
                for each (var style:String in STYLES) {
                    trace("  " + style + ": " + matrix(elements).decompose(style).length + " vectors");
                }
            }
        }

        private static function testDefaultStyle():void {
            trace("// default style");
            var m:Matrix3D = new Matrix3D();
            m.appendRotation(30, new Vector3D(1, 2, 3));
            var first:Vector.<Vector3D> = m.decompose();
            traceVector("  rotation", first[1], false);

            trace("fixed: " + first.fixed + ", length: " + first.length);
            trace("same vector: " + (first === m.decompose()));
        }

        private static function matrix(e:Array):Matrix3D {
            return new Matrix3D(Vector.<Number>([
                e[0], e[1], e[2], 0,
                e[3], e[4], e[5], 0,
                e[6], e[7], e[8], 0,
                1, 2, 3, 1
            ]));
        }

        private static function decompose(label:String, m:Matrix3D):void {
            trace("// " + label);
            for each (var style:String in STYLES) {
                try {
                    var components:Vector.<Vector3D> = m.decompose(style);
                    trace("  " + style);
                    traceVector("  translation", components[0], true);
                    traceVector("  rotation", components[1], style != Orientation3D.EULER_ANGLES);
                    traceVector("  scale", components[2], true);
                } catch (e:Error) {
                    trace(Object(e).constructor);
                    trace(e.getStackTrace());
                }
            }
        }

        private static function traceVector(label:String, v:Vector3D, withW:Boolean):void {
            trace(label + ": " + v.x + " " + v.y + " " + v.z + (withW ? " " + v.w : ""));
        }
    }
}
