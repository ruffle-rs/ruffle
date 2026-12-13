package {
    import flash.display.DisplayObject;
    import flash.display.Sprite;
    import flash.geom.Matrix;
    import flash.geom.Point;

    public class Test extends Sprite {
        public function Test() {
            scales();
            edges();
            pureScales();
            translations();
        }

        private function scales():void {
            for each (var scale:Number in [1 / 1024, 1 / 4096, 1 / 8192, 1 / 65536, 1 / 65536 - Math.pow(2, -69)]) {
                var s:Sprite = bigRect();
                s.x = 100;
                s.y = 100;
                s.scaleX = scale;
                s.scaleY = scale;
                addChild(s);
                trace("scale " + scale + ": " + probe(s));
                removeChild(s);
            }

            // Each matrix on its own has a scale of 1/64; only their product has a tiny determinant.
            var parent:Sprite = new Sprite();
            parent.x = 100;
            parent.y = 100;
            parent.scaleX = 1 / 64;
            parent.scaleY = 1 / 64;
            var child:Sprite = bigRect();
            child.scaleX = 1 / 64;
            child.scaleY = 1 / 64;
            parent.addChild(child);
            addChild(parent);
            trace("nested child: " + probe(child));
            trace("nested parent: " + probe(parent));
            removeChild(parent);
        }

        // Large enough to still cover the probed point at a scale of 1/65536.
        private function bigRect():Sprite {
            var s:Sprite = new Sprite();
            s.graphics.beginFill(0xFF0000);
            s.graphics.drawRect(0, 0, 100000, 100000);
            return s;
        }

        private function probe(obj:DisplayObject):String {
            return "globalToLocal " + obj.globalToLocal(new Point(100.5, 100.5)) +
                ", hitTestPoint " + obj.hitTestPoint(100.5, 100.5, true);
        }

        private function edges():void {
            // Each case runs as a pure scale (c 0) and with c = 1. c only reaches the y column,
            // and the probed point has y = 0.
            withAndWithoutC("d 2^-126", 1, Math.pow(2, -126), 100); // smallest normal float32
            withAndWithoutC("d 2^-127", 1, Math.pow(2, -127), 100); // subnormal
            withAndWithoutC("d 2^-149", 1, Math.pow(2, -149), 100); // smallest subnormal
            withAndWithoutC("d -2^-149", 1, -Math.pow(2, -149), 100);
            withAndWithoutC("d 0", 1, 0, 100);
            withAndWithoutC("a 1e10 d 1e-40", 1e10, 1e-40, 0); // subnormal d, normal a * d
            withAndWithoutC("a d 1e20", 1e20, 1e20, 0); // a * d overflows float32
            // NaN and infinite entries, with c = 1.
            trace("a NaN: " + local(new Matrix(NaN, 0, 1, 1, 0, 0), 100.5, 0));
            trace("a Infinity: " + local(new Matrix(Infinity, 0, 1, 1, 0, 0), 100.5, 0));
            trace("d NaN: " + local(new Matrix(1, 0, 1, NaN, 100, 0), 100.5, 0));
            trace("d Infinity: " + local(new Matrix(1, 0, 1, Infinity, 100, 0), 100.5, 0));
            trace("d -Infinity: " + local(new Matrix(1, 0, 1, -Infinity, 100, 0), 100.5, 0));
            // a * d and b * c are equal in float32 but not in exact arithmetic.
            trace("cancel: " + local(new Matrix(1 + Math.pow(2, -23), 1, 1, 1 - Math.pow(2, -24), 0, 0), 0.05, 0));
            trace("no cancel: " + local(new Matrix(1 + Math.pow(2, -23), 1, 1, 1, 0, 0), 0.05, 0));
            trace("scale 3e-6: " + local(new Matrix(3e-6, 0, 0, 3e-6, 100, 100), 100.5, 100.5));
            trace("rotated, det 5e-8: " + local(new Matrix(1e-4, 2e-4, -2e-4, 1e-4, 100, 100), 100.5, 100.5));
        }

        // Every pure scale with a and d from 0, 1, NaN and Infinity.
        private function pureScales():void {
            var values:Array = [0, 1, NaN, Infinity];
            for each (var a:Number in values) {
                for each (var d:Number in values) {
                    trace("a " + a + " d " + d + ": " + local(new Matrix(a, 0, 0, d, 0, 0), 100.5, 50.25) +
                        ", translated " + local(new Matrix(a, 0, 0, d, 20, 10), 100.5, 50.25));
                }
            }
        }

        private function withAndWithoutC(name:String, a:Number, d:Number, tx:Number):void {
            trace(name + ": c 0 " + local(new Matrix(a, 0, 0, d, tx, 0), 100.5, 0) +
                ", c 1 " + local(new Matrix(a, 0, 1, d, tx, 0), 100.5, 0));
        }

        // Ordinary matrices with large translations, where the last twip depends on how the
        // inverse is rounded.
        private function translations():void {
            var matrices:Array = [
                [new Matrix(0.9896687269210815, 6.183603763580322, 0.2217133343219757, -0.8592734336853027, 48899.9, 46602.4), 679.65, -780.8],
                [new Matrix(0.11483930051326752, -0.6153295636177063, -0.20393045246601105, 2.88234281539917, 14832.3, 43133.15), -484.1, 259.3],
                [new Matrix(3.15385365486145, 1.2377461194992065, 1.8607524633407593, 0.7510890364646912, -21966.3, -23941.95), -619.2, 264.85],
                [new Matrix(-2.431230306625366, 0.11223024874925613, 5.134919166564941, -0.2990177869796753, 44761.25, 34826.65), 237.7, -7.4],
                [new Matrix(0.0033320572692900896, 0, 0, 0.010955226607620716, 34931.45, -7388.2), 417.9, -287.45],
                [new Matrix(-0.9484755992889404, 0, 0, 0.15199267864227295, 11724.1, 47138.3), -748.8, 396.8]
            ];
            for each (var m:Array in matrices) {
                trace(m[0] + ": " + local(m[0], m[1], m[2]));
            }
        }

        private function local(m:Matrix, x:Number, y:Number):String {
            var s:Sprite = new Sprite();
            s.transform.matrix = m;
            addChild(s);
            var p:Point = s.globalToLocal(new Point(x, y));
            removeChild(s);
            return p.toString();
        }
    }
}
