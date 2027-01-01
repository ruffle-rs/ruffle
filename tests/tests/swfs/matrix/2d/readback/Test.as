package {
    import flash.display.*;
    import flash.utils.ByteArray;
    import flash.system.fscommand;

    public class Test extends MovieClip {
        private var props: Array = ["scaleX", "scaleY", "rotation", "x", "y", "width", "height"];

        public function Test() {
            super();

            testReadback();
            trace("");

            fscommand("quit");
        }

        private function testReadback(): void {
            for each (var prop: String in props) {
                genValues(prop, function(val: Number): void {
                    var s: Sprite = new Sprite();

                    setPrint(s, prop, val);
                    getPrint(s, prop);
                });
            }
        }

        private function setPrint(s: Sprite, prop: String, val: Number): void {
            trace("s[" + prop + "] <- " + val);
            s[prop] = val;
        }

        private function getPrint(s: Sprite, prop: String): void {
            trace("s[" + prop + "] -> " + s[prop]);
        }

        private function genValues(prop: String, f: *): void {
            var i: int;
            var j: int;

            var vals: Array = [];

            vals = vals.concat([
                unhex("80000000").readFloat(), // -0
                unhex("00000000").readFloat(), // +0
                unhex("80000001").readFloat(), // biggest negative
                unhex("00000001").readFloat(), // smallest positive
                unhex("FF800000").readFloat(), // -Infinity
                unhex("7F800000").readFloat(), // +Infinity
                unhex("FF800001").readFloat(), // -NaN
                unhex("7F800001").readFloat(), // +NaN

                unhex("BF800000").readFloat(), // -1.0
                unhex("3F800000").readFloat(), // +1.0
                unhex("BF800001").readFloat(), // -1.0-eps
                unhex("3F800001").readFloat(), // +1.0+eps
                unhex("BF7FFFFF").readFloat(), // -1.0+eps
                unhex("3F7FFFFF").readFloat(), // +1.0-eps

                unhex("BFC00000").readFloat(), // -1.5
                unhex("3FC00000").readFloat(), // +1.5
                unhex("BFC00001").readFloat(), // -1.5-eps
                unhex("3FC00001").readFloat(), // +1.5+eps
                unhex("BFBFFFFF").readFloat(), // -1.5+eps
                unhex("3FBFFFFF").readFloat(), // +1.5-eps

                unhex("C0000000").readFloat(), // -2.0
                unhex("40000000").readFloat(), // +2.0
                unhex("C0000001").readFloat(), // -2.0-eps
                unhex("40000001").readFloat(), // +2.0+eps
                unhex("BFFFFFFF").readFloat(), // -2.0+eps
                unhex("3FFFFFFF").readFloat(), // +2.0-eps

                unhex("BF000000").readFloat(), // -0.5
                unhex("3F000000").readFloat(), // +0.5
                unhex("BEFFFFFF").readFloat(), // -0.5+eps
                unhex("3EFFFFFF").readFloat(), // +0.5-eps

                unhex("BEAAAAAB").readFloat(), // -0.333..
                unhex("3EAAAAAB").readFloat(), // +0.333..
            ]);

            if (prop == "rotation") {
                vals = vals.concat([
                    Math.PI/4*(-8),
                    Math.PI/4*(-7),
                    Math.PI/4*(-6),
                    Math.PI/4*(-5),
                    Math.PI/4*(-4),
                    Math.PI/4*(-3),
                    Math.PI/4*(-2),
                    Math.PI/4*(-1),
                    Math.PI/4*(+1),
                    Math.PI/4*(+2),
                    Math.PI/4*(+3),
                    Math.PI/4*(+4),
                    Math.PI/4*(+5),
                    Math.PI/4*(+6),
                    Math.PI/4*(+7),
                    Math.PI/4*(+8),
                ]);
            }

            for(i = 0; i < vals.length; i++) {
                f(vals[i]);
            }

            f(65535);
            f(65536);

            f(1073741823); // A value from from_gnash/misc-swfc.all/matrix_accuracy_test1
            f(1073741568); // A value from from_gnash/misc-swfc.all/matrix_accuracy_test1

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
