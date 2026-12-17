package {
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.geom.Matrix;

    public class Test extends Sprite {
        public function Test() {
            var cos30:Number = Math.cos(Math.PI / 6);
            var sin30:Number = Math.sin(Math.PI / 6);
            var matrices:Array = [
                new Matrix(2, 0, 0.5, 1),
                new Matrix(1, 0.5, 0.3, 1),
                new Matrix(1, -0.3, 0.6, 0.8),
                new Matrix(1, 0, 1, 0.2),
                new Matrix(1, 0, 0.5, 0.866),
                new Matrix(1, 0, 0.2, 1),
                new Matrix(1, 0, 0.1, 1),
                new Matrix(cos30, sin30, 1, 1)
            ];

            for each (var matrix:Matrix in matrices) {
                test(matrix, "scaleX", 2);
                test(matrix, "scaleY", 2);
                test(matrix, "rotation", 20);
                test(matrix, "width", 200);
                test(matrix, "height", 80);
            }

            trace("Done");
        }

        private function test(matrix:Matrix, property:String, value:Number):void {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(0xFF0000);
            shape.graphics.drawRect(0, 0, 100, 50);
            shape.graphics.endFill();
            addChild(shape);

            shape.transform.matrix = matrix;
            shape[property] = value;

            trace(describe(matrix) + " " + property + " = " + value + ": " + describe(shape.transform.matrix) +
                ", width " + shape.width + ", height " + shape.height);
        }

        private function describe(matrix:Matrix):String {
            return "(" + matrix.a.toFixed(6) + ", " + matrix.b.toFixed(6) + ", " +
                matrix.c.toFixed(6) + ", " + matrix.d.toFixed(6) + ")";
        }
    }
}
