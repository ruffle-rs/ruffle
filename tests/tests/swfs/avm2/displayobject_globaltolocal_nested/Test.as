package {
    import flash.display.Sprite;
    import flash.geom.Matrix;
    import flash.geom.Point;

    public class Test extends Sprite {
        public function Test() {
            var negativeZero:Number = -1 / Infinity;
            nested("scale 2 3, child d NaN", new Matrix(2, 0, 0, 3, 5, 7), new Matrix(1, 0, 0, NaN, 20, 10));
            nested("scale 2 3, child a Infinity", new Matrix(2, 0, 0, 3, 5, 7), new Matrix(Infinity, 0, 0, 1, 20, 10));
            nested("scale -2 -3, child d Infinity", new Matrix(-2, 0, 0, -3, 5, 7), new Matrix(1, 0, 0, Infinity, 20, 10));
            nested("d NaN, child identity", new Matrix(1, 0, 0, NaN, 5, 7), new Matrix(1, 0, 0, 1, 20, 10));
            nested("a Infinity, child identity", new Matrix(Infinity, 0, 0, 1, 5, 7), new Matrix(1, 0, 0, 1, 20, 10));
            nested("b NaN, child a 0", new Matrix(1, NaN, 0, 1, 5, 7), new Matrix(0, 0, 0, 1, 20, 10));
            nested("b -0 d NaN, child identity", new Matrix(1, negativeZero, 0, NaN, 5, 7), new Matrix(1, 0, 0, 1, 20, 10));
            nested("c -0, child d NaN", new Matrix(2, 0, negativeZero, 3, 5, 7), new Matrix(1, 0, 0, NaN, 20, 10));
            grid([0, negativeZero, NaN], ["0", "-0", "NaN"]);
            concatenated("scale -1 1, child a 0", new Matrix(-1, 0, 0, 1, 5, 7), new Matrix(0, 0, 0, 1, 20, 10));
            concatenated("scale 1 -1, child d 0", new Matrix(1, 0, 0, -1, 5, 7), new Matrix(1, 0, 0, 0, 20, 10));
            concatenated("scale -2 -3, child a 0", new Matrix(-2, 0, 0, -3, 5, 7), new Matrix(0, 0, 0, 1, 20, 10));
            concatenated("scale -2 -3, child d 0", new Matrix(-2, 0, 0, -3, 5, 7), new Matrix(1, 0, 0, 0, 20, 10));
        }

        private function concatenated(name:String, parentMatrix:Matrix, childMatrix:Matrix):void {
            var parent:Sprite = new Sprite();
            var child:Sprite = new Sprite();
            parent.transform.matrix = parentMatrix;
            child.transform.matrix = childMatrix;
            parent.addChild(child);
            addChild(parent);
            var m:Matrix = child.transform.concatenatedMatrix;
            trace(name + ": a " + signed(m.a) + ", d " + signed(m.d));
            removeChild(parent);
        }

        private function signed(x:Number):String {
            return x == 0 && 1 / x < 0 ? "-0" : String(x);
        }

        // Every parent with entries from `values`, against every child with entries from 0 and NaN.
        // One line per parent: one character per child, "." when globalToLocal returns the point
        // unchanged, "0" when it returns (0, 0). Children count up in binary, a highest, NaN as 1.
        private function grid(values:Array, names:Array):void {
            var parent:Sprite = new Sprite();
            var child:Sprite = new Sprite();
            parent.addChild(child);
            addChild(parent);
            var n:int = values.length;
            for (var i:int = 0; i < n * n * n * n; i++) {
                var a:int = int(i / (n * n * n)) % n;
                var b:int = int(i / (n * n)) % n;
                var c:int = int(i / n) % n;
                var d:int = i % n;
                parent.transform.matrix = new Matrix(values[a], values[b], values[c], values[d], 5, 7);
                var line:String = names[a] + " " + names[b] + " " + names[c] + " " + names[d] + ": ";
                for (var j:int = 0; j < 16; j++) {
                    child.transform.matrix = new Matrix(j & 8 ? NaN : 0, j & 4 ? NaN : 0, j & 2 ? NaN : 0, j & 1 ? NaN : 0, 20, 10);
                    var local:Point = child.globalToLocal(new Point(100.5, 50.25));
                    if (local.x == 100.5 && local.y == 50.25) {
                        line += ".";
                    } else if (local.x == 0 && local.y == 0) {
                        line += "0";
                    } else {
                        line += "?";
                    }
                }
                trace(line);
            }
            removeChild(parent);
        }

        private function nested(name:String, parentMatrix:Matrix, childMatrix:Matrix):void {
            var parent:Sprite = new Sprite();
            var child:Sprite = new Sprite();
            parent.transform.matrix = parentMatrix;
            child.transform.matrix = childMatrix;
            parent.addChild(child);
            addChild(parent);
            trace(name + ": " + child.globalToLocal(new Point(100.5, 50.25)));
            removeChild(parent);
        }
    }
}
