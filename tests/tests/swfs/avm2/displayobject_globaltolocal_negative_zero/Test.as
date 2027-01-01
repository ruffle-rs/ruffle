package {
    import flash.display.Sprite;
    import flash.geom.Matrix;
    import flash.geom.Point;

    public class Test extends Sprite {
        public function Test() {
            var negativeZero:Number = -1 / Infinity;
            var values:Array = [0, negativeZero, NaN];
            var names:Array = ["0", "-0", "NaN"];
            var parent:Sprite = new Sprite();
            var child:Sprite = new Sprite();
            parent.addChild(child);
            addChild(parent);
            // One line per parent: one character per child, "." when globalToLocal returns the point
            // unchanged, "0" when it returns (0, 0). Children count up in base 3 over 0, -0 and NaN,
            // a highest.
            for (var i:int = 0; i < 81; i++) {
                parent.transform.matrix = matrix(values, i, 5, 7);
                var line:String = names[int(i / 27) % 3] + " " + names[int(i / 9) % 3] + " " + names[int(i / 3) % 3] + " " + names[i % 3] + ": ";
                for (var j:int = 0; j < 81; j++) {
                    child.transform.matrix = matrix(values, j, 20, 10);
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

        private function matrix(values:Array, i:int, tx:Number, ty:Number):Matrix {
            return new Matrix(values[int(i / 27) % 3], values[int(i / 9) % 3], values[int(i / 3) % 3], values[i % 3], tx, ty);
        }
    }
}
