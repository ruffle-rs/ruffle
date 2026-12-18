package {
    import flash.display.Sprite;
    import flash.geom.Matrix3D;
    import flash.geom.Orientation3D;
    import flash.geom.Vector3D;

    // Checks the precision of Matrix3D.recompose, with:
    // - angles whose sines and cosines aren't exact
    // - angles that don't fit an f32
    // - quaternions and axis-angle rotations
    // - signed zeros in the resulting cells
    // - f32 angles where glibc's f32 sine or cosine differs from the f64 one
    //   rounded to f32
    public class Test extends Sprite {
        public function Test() {
            recompose(Math.PI / 2, 0, 0);
            recompose(0, Math.PI, 0);
            recompose(0, 0, Math.PI / 2);
            recompose(Math.PI / 2, Math.PI, 0);
            recompose(0.1, 1 / 3, 2);
            recompose(1e-40, 16777217, 0);
            recompose(1e39, 0, 0);

            var h:Number = Math.SQRT1_2;
            recompose(h, 0, 0, h, Orientation3D.QUATERNION);
            recompose(0.5, 0.5, 0.5, 0.5, Orientation3D.QUATERNION);
            recompose(0.1, 0.3, 0.5, Math.sqrt(1 - 0.35), Orientation3D.QUATERNION);

            recompose(1, 0, 0, Math.PI, Orientation3D.AXIS_ANGLE);
            recompose(0, 1, 0, Math.PI / 2, Orientation3D.AXIS_ANGLE);
            recompose(0.6, 0, 0.8, 1 / 3, Orientation3D.AXIS_ANGLE);
            recompose(0.1, 0.2, 0.3, 2, Orientation3D.AXIS_ANGLE);
            recompose(-2, 0, 0, 3, Orientation3D.AXIS_ANGLE);
            recompose(0, 0, 0, 1, Orientation3D.AXIS_ANGLE);
            recompose(1e-30, 1e-30, 0, 1, Orientation3D.AXIS_ANGLE);
            recompose(1e20, 0, 0, 1, Orientation3D.AXIS_ANGLE);
            recompose(NaN, 0, 0, 1, Orientation3D.AXIS_ANGLE);
            recompose(1, 0, 0, Infinity, Orientation3D.AXIS_ANGLE);

            // rawData traces -0 as 0, so these trace each cell separately.
            trace("// Signed zeros");
            signedZeros(0, Math.PI, 0);
            signedZeros(Math.PI, 0, 0);
            signedZeros(0, 0, Math.PI);
            signedZeros(-0, -0, -0);
            signedZeros(Math.PI, Math.PI, Math.PI);
            signedZeros(0, 0, 0, -1, Orientation3D.QUATERNION);
            signedZeros(-0, 0, 0, 1, Orientation3D.QUATERNION);
            signedZeros(-0, -0, -0, 1, Orientation3D.QUATERNION);
            signedZeros(1, 0, 0, 0, Orientation3D.QUATERNION);
            signedZeros(0, 1, 0, -0, Orientation3D.QUATERNION);
            signedZeros(0, 0, -1, -0, Orientation3D.AXIS_ANGLE);
            signedZeros(0, 0, 1, Math.PI, Orientation3D.AXIS_ANGLE);
            signedZeros(-0, -0, -0, 1, Orientation3D.AXIS_ANGLE);
            signedZeros(1, 0, 0, 0, Orientation3D.AXIS_ANGLE);

            trace("// Sines and cosines");
            var sineAngles:Array = [0.4815012812614441, 606.0857543945312, 0.13553789258003235, 2.8316051959991455,
                60.06520462036133, 15.027755737304688, 37.413082122802734, 0.5207757353782654,
                2.6634387969970703, 6169.77685546875, 0.21781115233898163, 0.2319500893354416];
            var cosineAngles:Array = [1.1944111585617065, 121.57865905761719, 4.0298662185668945, 54.199039459228516,
                4.117702960968018, 1.8706735372543335, 68.02912902832031, 14.864770889282227,
                149.47447204589844, 108.9009780883789, 174.0166473388672, 287.73150634765625];
            for each (var angle:Number in sineAngles.concat(cosineAngles)) {
                var matrix:Matrix3D = new Matrix3D();
                matrix.recompose(new <Vector3D>[new Vector3D(), new Vector3D(angle, 0, 0), new Vector3D(1, 1, 1)]);
                var sine:Number = matrix.rawData[6];
                var cosine:Number = matrix.rawData[5];
                trace("x rotation " + angle + ": sine " + sine + ", cosine " + cosine);
            }
        }

        private function recompose(x:Number, y:Number, z:Number, w:Number = 0,
                orientation:String = "eulerAngles"):void {
            var matrix:Matrix3D = new Matrix3D();
            matrix.recompose(new <Vector3D>[
                new Vector3D(1, 2, 3),
                new Vector3D(x, y, z, w),
                new Vector3D(1, 2, 0.5)
            ], orientation);
            trace(orientation + " (" + x + ", " + y + ", " + z + ", " + w + "): " + matrix.rawData);
        }

        private function signedZeros(x:Number, y:Number, z:Number, w:Number = 0,
                orientation:String = "eulerAngles"):void {
            var matrix:Matrix3D = new Matrix3D();
            matrix.recompose(new <Vector3D>[
                new Vector3D(),
                new Vector3D(x, y, z, w),
                new Vector3D(1, 1, 1)
            ], orientation);
            var cells:Array = [];
            for each (var value:Number in matrix.rawData) {
                cells.push(cell(value));
            }
            trace(orientation + " (" + cell(x) + ", " + cell(y) + ", " + cell(z) + ", " + cell(w) + "): " + cells.join(","));
        }

        private static function cell(v:Number):String {
            return v == 0 && 1 / v < 0 ? "-0" : String(v);
        }
    }
}
