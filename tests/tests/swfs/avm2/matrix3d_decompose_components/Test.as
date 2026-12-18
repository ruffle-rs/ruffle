package {
    import flash.display.Sprite;
    import flash.geom.Matrix3D;
    import flash.geom.Orientation3D;
    import flash.geom.Vector3D;

    // Checks the results of Matrix3D.decompose for all orientations, with:
    // - random matrices, also with skew and perspective cells
    // - special values in each cell
    // - mirroring, also a fine sweep where the axes are only almost mirrored,
    //   and mirrored axes that are a bit longer or shorter than 1
    // - gimbal lock, also with signed zeros, and with X columns whose squared
    //   length is tiny or subnormal
    // - ties between the quaternion branches (all signed permutation matrices)
    // - scales close to 1 and -1
    // - tiny rotations, extreme scales and tiny determinants
    // - quaternions with w = -1
    //
    // The matrices are only built from literals, basic arithmetic and
    // Math.sqrt (which is correctly rounded), so that they are the same in any player.
    public class Test extends Sprite {
        private static const BASE:Array = [0.8, 0.3, -0.2, 0, -0.4, 1.7, 0.5, 0, 0.3, -0.6, 2.2, 0, 10, 20, 30, 1];
        private static const MIRRORED:Array = [-0.8, 0.3, -0.2, 0, -0.4, 1.7, 0.5, 0, 0.3, -0.6, 2.2, 0, 10, 20, 30, 1];

        private var seed:Number = 25235;

        public function Test() {
            randomMatrices();
            specialValues();
            mirroring();
            almostMirrored();
            mirroredNotNormalized();
            gimbalLock();
            quaternionBranches();
            signedPermutations();
            scalesCloseToOne();
            tinyRotations();
            extremeScales();
            tinyDeterminants();
            quaternionsWithNegativeW();
            trace("Done");
        }

        private function randomMatrices():void {
            trace("// Random matrices");
            for (var i:int = 0; i < 150; i++) {
                run("random", randomMatrix(false));
            }

            trace("// Random matrices with perspective cells");
            for (i = 0; i < 100; i++) {
                run("random", randomMatrix(true));
            }
        }

        private function specialValues():void {
            trace("// Special values in each cell");
            for (var index:int = 0; index < 16; index++) {
                for each (var value:Number in [NaN, Infinity, -Infinity, -0, 2]) {
                    var raw:Array = BASE.concat();
                    raw[index] = value;
                    run("m" + index + "=" + value, raw);
                }
            }
        }

        private function mirroring():void {
            trace("// Mirrored matrices with perspective cells");
            for each (var cells:Array in [[3], [7], [11], [3, 7], [3, 11], [7, 11], [3, 7, 11]]) {
                for each (var value:Number in [0.0001, 0.001, 0.003, 0.005, 0.01, 0.1, -1]) {
                    var raw:Array = MIRRORED.concat();
                    for each (var index:int in cells) {
                        raw[index] = value;
                    }
                    run("m" + cells.join("+m") + "=" + value, raw);
                }
            }

            trace("// Mirrored matrices with special values in the perspective cells");
            for each (var perspectiveCell:int in [3, 7, 11]) {
                for each (var special:Number in [NaN, Infinity, -Infinity]) {
                    var specialRaw:Array = MIRRORED.concat();
                    specialRaw[perspectiveCell] = special;
                    run("m" + perspectiveCell + "=" + special, specialRaw);
                }
            }
        }

        private function almostMirrored():void {
            // Only prints the values where scale.z changes its sign, as the
            // other results barely change.
            trace("// Almost mirrored matrices");
            var wasMirrored:Boolean = false;
            for (var i:int = 0; i < 500; i++) {
                var value:Number = 0.1195 + i * 0.000005;
                var raw:Array = MIRRORED.concat();
                raw[7] = value;
                raw[11] = value;
                var scale:Vector3D = new Matrix3D(Vector.<Number>(raw)).decompose()[2];
                var mirrored:Boolean = scale.z < 0;
                if (i == 0 || mirrored != wasMirrored) {
                    trace("m7+m11=" + value + ": scale.z " + scale.z);
                }
                wasMirrored = mirrored;
            }
        }

        private function mirroredNotNormalized():void {
            // The squared lengths of these Z columns are subnormal, so the
            // normalized Z axes are a bit longer or shorter than 1.
            trace("// Mirrored axes that aren't normalized exactly");
            for each (var z:Number in [3.2911729330218102e-21, 4.532397629887584e-21, 5.880044484385525e-21, 5.4655353129266094e-21]) {
                run("z column 0,0,-" + z, [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, -z, 0, 0, 0, 0, 1]);
            }

            run("z column 6.6e-23,0,-1.3e-23", [0, -0.28, 0.96, 3.4924596548080444e-10, 0, 0.96, -0.27999988198280334, 2.980232238769531e-7, 6.617444900424221e-23, 0, -1.3234889800848443e-23, 0, 0, 0, 0, 1]);
        }

        private function gimbalLock():void {
            trace("// Gimbal lock");
            run("m2=-1", [0, 0, -1, 0, 0.6, 0.8, 0, 0, 0.8, -0.6, 0, 0, 0, 0, 0, 1]);
            run("m2=1", [0, 0, 1, 0, 0.6, 0.8, 0, 0, -0.8, 0.6, 0, 0, 0, 0, 0, 1]);
            for each (var m2:Number in [0.99999994, 0.9999999, 0.999999, -0.99999994, -0.9999999, -0.999999]) {
                var c:Number = Math.sqrt(1 - m2 * m2);
                run("m2=" + m2, [c, 0, m2, 0, 0, 1, 0, 0, -m2, 0, c, 0, 0, 0, 0, 1]);
            }

            run("m2=-1, signed zeros 1", [-0, 0, -1, 0, 0.6, 0.8, 0, 0, 0.8, -0.6, -0, 0, 0, 0, 0, 1]);
            run("m2=1, signed zeros 1", [-0, -0, 1, 0, 0.6, 0.8, 0, 0, -0.8, 0.6, -0, 0, 0, 0, 0, 1]);
            run("m2=-1, signed zeros 2", [0, -0, -1, 0, -0.6, -0.8, 0, 0, 0.8, -0.6, 0, 0, 0, 0, 0, 1]);
            run("m2=-1, signed zeros 3", [-0, -0, -1, 0, -0.6, 0.8, 0, 0, 0.8, 0.6, -0, 0, 0, 0, 0, 1]);

            // The squares of these X columns are subnormal or close to it.
            for each (var z:Number in [1e-20, -1e-20, 3e-20, -3e-20, 1.5e-20, 7e-21, 1e-21, 2e-22, 5e-23, 1e-19, 3e-19]) {
                var sign:Number = z > 0 ? 1 : -1;
                run("x column 0,0," + z, [0, 0, z, 0, 0.6, 0.8, 0, 0, -0.8 * sign, 0.6 * sign, 0, 0, 0, 0, 0, 1]);
                run("x column 1e-30,0," + z, [1e-30, 0, z, 0, 0.6, 0.8, 0, 0, -0.8 * sign, 0.6 * sign, 0, 0, 0, 0, 0, 1]);
            }
            for each (z in [1e-20, -1e-20]) {
                sign = z > 0 ? 1 : -1;
                run("x column 0,0," + z + ", other axes 1", [0, 0, z, 0, 0.28, -0.96, 0, 0, 0.96 * sign, 0.28 * sign, 0, 0, 0, 0, 0, 1]);
                run("x column 0,0," + z + ", other axes 2", [0, 0, z, 0, -0.6, 0.8, 0, 0, -0.8 * sign, -0.6 * sign, 0, 0, 0, 0, 0, 1]);
            }
        }

        private function quaternionBranches():void {
            trace("// Ties between the quaternion branches");
            for each (var d:Array in [[1, -1, -1], [-1, 1, -1], [-1, -1, 1], [-1, -1, -1], [1, 1, -1], [0.5, 0.5, -1], [-0.5, -0.5, 1]]) {
                run("diagonal " + d.join(","), [d[0], 0, 0, 0, 0, d[1], 0, 0, 0, 0, d[2], 0, 0, 0, 0, 1]);
            }
            run("permutation 1", [0, 1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 1]);
            run("permutation 2", [0, 0, 1, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1]);
            run("permutation 3", [0, 1, 0, 0, 1, 0, 0, 0, 0, 0, -1, 0, 0, 0, 0, 1]);
            run("half turn 1", [-0.6, 0.8, 0, 0, 0.8, 0.6, 0, 0, 0, 0, -1, 0, 0, 0, 0, 1]);
            run("half turn 2", [-0.28, 0, 0.96, 0, 0, -1, 0, 0, 0.96, 0, 0.28, 0, 0, 0, 0, 1]);
        }

        private function signedPermutations():void {
            trace("// Signed permutation matrices");
            for each (var zero:Number in [0, -0]) {
                for each (var permutation:Array in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]]) {
                    for (var signs:int = 0; signs < 8; signs++) {
                        var raw:Array = [zero, zero, zero, 0, zero, zero, zero, 0, zero, zero, zero, 0, 0, 0, 0, 1];
                        for (var column:int = 0; column < 3; column++) {
                            var negative:Boolean = (signs & (1 << column)) != 0;
                            raw[column * 4 + permutation[column]] = negative ? -1 : 1;
                        }
                        run("permutation " + permutation.join("") + ", signs " + signs + ", zeros " + cell(zero), raw);
                    }
                }
            }
        }

        private function scalesCloseToOne():void {
            trace("// Scales close to 1");
            for each (var base:Number in [0.999, 1.001]) {
                for (var i:int = -15; i <= 15; i++) {
                    var s:Number = base + i * 1.2e-8;
                    run("scale " + s, [s, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0.5, 0, 0, 0, 0, 1]);
                    run("mirrored scale " + s, [2, 0, 0, 0, 0, 0.5, 0, 0, 0, 0, -s, 0, 0, 0, 0, 1]);
                    run("y scale " + s, [2, 0, 0, 0, 0, s, 0, 0, 0, 0, 0.5, 0, 0, 0, 0, 1]);
                    run("z scale " + s, [2, 0, 0, 0, 0, 0.5, 0, 0, 0, 0, s, 0, 0, 0, 0, 1]);
                }
            }

            // A rotation whose X column is scaled by a value close to 1.
            for each (var x:Number in [1.0005, 0.9995]) {
                run("rotation, scale " + x + ",1,1", [0.8 * x, 0.6 * x, 0, 0, -0.6, 0.8, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
                run("rotation, scale " + x + ",1,-" + x, [0.8 * x, 0.6 * x, 0, 0, -0.6, 0.8, 0, 0, 0, 0, -x, 0, 0, 0, 0, 1]);
            }
        }

        private function tinyRotations():void {
            trace("// Tiny rotations");
            for each (var size:Number in [1e-1, 1e-2, 1e-3, 1e-4, 1e-5, 1e-6, 1e-7, 1e-8, 1e-9, 0]) {
                for (var i:int = 0; i < 3; i++) {
                    var x:Number = size * uniform(-1, 1);
                    var y:Number = size * uniform(-1, 1);
                    var z:Number = size * uniform(-1, 1);
                    var w:Number = Math.sqrt(1 - x * x - y * y - z * z);
                    run("rotation " + size, quaternionMatrix(x, y, z, w));
                }
            }
        }

        private function extremeScales():void {
            trace("// Extreme scales");
            for each (var s:Array in [[1e-20, 1, 1], [1, 1e20, 1], [1, 1, 1e-30], [1e20, 1e-20, 1], [-1e15, 1e-15, 1e10]]) {
                var raw:Array = quaternionMatrix(0.1, 0.2, 0.3, Math.sqrt(0.86));
                for (var i:int = 0; i < 3; i++) {
                    for (var k:int = 0; k < 3; k++) {
                        raw[i * 4 + k] *= s[i];
                    }
                }
                run("scale " + s.join(","), raw);
            }
        }

        private function tinyDeterminants():void {
            trace("// Tiny determinants");
            for each (var d:Array in [[1e-20, 1e-20, 1], [1e-15, 1e-15, 1e-15], [1e-13, 1e-13, 1e-13], [1e-12, 1e-12, 1e-12], [1e-25, 1, 1]]) {
                run("diagonal " + d.join(","), [d[0], 0, 0, 0, 0, d[1], 0, 0, 0, 0, d[2], 0, 0, 0, 0, 1]);
            }
        }

        private function quaternionsWithNegativeW():void {
            trace("// Quaternions with w = -1");
            run("w = -1, 1", [0, -1, 0, 2, 0, 0, -1, 0, -4.336808689942018e-18, 6.661338147750939e-16, -1.1368683772161603e-13, 1, 0, 0, 0, 1]);
            run("w = -1, 2", [0, 1, 0, -1, 0, 7.105427357601002e-14, -1, 0, -2.1316363387965942e-14, 0, -1, 1, 0, 0, 0, 1]);
            run("w = -1, 3", [-2.3283064365386963e-10, 1.6543612251060553e-24, 7, 2, -1.7763568394002505e-15, 0, 1, 2, -1, 0, 4.1359030627651384e-24, -8.326672684688674e-17, 0, 0, 0, 1]);
        }

        private function quaternionMatrix(x:Number, y:Number, z:Number, w:Number):Array {
            return [
                1 - 2 * (y * y + z * z), 2 * (x * y + w * z), 2 * (x * z - w * y), 0,
                2 * (x * y - w * z), 1 - 2 * (x * x + z * z), 2 * (y * z + w * x), 0,
                2 * (x * z + w * y), 2 * (y * z - w * x), 1 - 2 * (x * x + y * y), 0,
                0, 0, 0, 1
            ];
        }

        private function randomMatrix(perspective:Boolean):Array {
            var raw:Array = [];
            for (var k:int = 0; k < 16; k++) {
                if (k == 3 || k == 7 || k == 11) {
                    raw.push(perspective ? uniform(-1, 1) : 0);
                } else if (k == 15) {
                    raw.push(1);
                } else {
                    raw.push(k >= 12 ? uniform(-1000, 1000) : uniform(-3, 3));
                }
            }
            return raw;
        }

        private function uniform(min:Number, max:Number):Number {
            seed = (seed * 16807) % 2147483647;
            return min + (max - min) * seed / 2147483647;
        }

        private static function cell(v:Number):String {
            return v == 0 && 1 / v < 0 ? "-0" : String(v);
        }

        private static function vector(v:Vector3D, withW:Boolean):String {
            return cell(v.x) + "," + cell(v.y) + "," + cell(v.z) + (withW ? "," + cell(v.w) : "");
        }

        private function run(label:String, raw:Array):void {
            var matrix:Matrix3D = new Matrix3D(Vector.<Number>(raw));
            trace(label);

            for each (var orientation:String in [Orientation3D.EULER_ANGLES, Orientation3D.QUATERNION, Orientation3D.AXIS_ANGLE]) {
                var components:Vector.<Vector3D> = matrix.decompose(orientation);
                // All W components are traced apart from rotation.w for
                // Euler angles, as Flash Player returns a value there that
                // differs between runs.
                var withW:Boolean = orientation != Orientation3D.EULER_ANGLES;
                trace("  " + orientation + ": " + vector(components[0], true) + " | " + vector(components[1], withW) + " | " + vector(components[2], true));
            }
        }
    }
}
