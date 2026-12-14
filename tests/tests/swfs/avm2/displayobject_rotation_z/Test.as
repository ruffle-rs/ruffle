package {
    import flash.display.Sprite;
    import flash.geom.Matrix;
    import flash.geom.Matrix3D;

    public class Test extends Sprite {
        public function Test() {
            testRotationZ();
            testRotationZAfterRotation();
            trace("// Done");
        }

        private function testRotationZ():void {
            trace("// rotationZ");
            for each (var v:Number in [0.1, 1.2599334716796875, 90]) {
                var s:Sprite = new Sprite();
                s.rotationZ = v;
                var m:Matrix = s.transform.matrix;
                var m3:Matrix3D = s.transform.matrix3D;
                trace(v + " -> matrix " + (m ? [m.a * 65536, m.b * 65536, m.c * 65536, m.d * 65536] : "null")
                    + ", matrix3D " + (m3 ? [m3.rawData[0], m3.rawData[1], m3.rawData[4], m3.rawData[5]] : "null")
                    + ", rotation " + s.rotation + ", rotationZ " + s.rotationZ);
            }
        }

        private function testRotationZAfterRotation():void {
            trace("// rotationZ after rotation");
            for each (var v:Number in [0.1, 1.2599334716796875, 90]) {
                var s:Sprite = new Sprite();
                s.rotation = v;
                trace(v + " -> rotationZ " + s.rotationZ);
            }
        }
    }
}
