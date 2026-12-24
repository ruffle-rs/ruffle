package {
    import flash.display.DisplayObject;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.geom.Matrix;
    import flash.media.Video;
    import flash.text.TextField;

    public class Test extends Sprite {
        public function Test() {
            var sizes:Array = [0, 50, 100];
            var scales:Array = [-100, -50, 0, 50, 200];
            var rotations:Array = [0, 10, 45, 90];

            for each (var w:Number in sizes) {
                for each (var h:Number in sizes) {
                    for each (var xscale:Number in scales) {
                        for each (var rotation:Number in rotations) {
                            test(w, h, xscale, 100, rotation, "width", 150);
                            test(w, h, xscale, 100, rotation, "height", 80);
                        }
                    }
                }
            }

            test(100, 50, 100, -50, 0, "width", 150);
            test(100, 50, 100, -50, 30, "height", 80);
            test(100, 50, -50, -100, 45, "width", 150);
            test(100, 50, 200, 50, 30, "height", 100);
            test(100, 50, 100, 100, 170, "width", 150);
            test(100, 50, 100, 100, -135, "height", 80);
            test(100, 50, 100, 100, 30, "width", 0);
            test(100, 50, 100, 100, 30, "height", 0);
            test(100, 50, 100, 100, 30, "height", -10);
            test(100, 50, 100, 100, 0, "width", -10);
            test(100, 50, 100, 100, 30, "width", NaN);
            test(100, 50, 100, 100, 0, "height", NaN);
            test(100, 50, 100, 100, 30, "width", Infinity);
            test(100, 50, 100, 100, 0, "height", 1e300);
            test(0, 0, 100, 100, 0, "width", Infinity);

            var matrices:Array = [
                new Matrix(1, 0, 1, 1),
                new Matrix(2, 0, -1, 1),
                new Matrix(1, 1, 0, 1),
                new Matrix(Math.cos(Math.PI / 6), Math.sin(Math.PI / 6), 0, 1),
                new Matrix(Math.cos(Math.PI / 18), Math.sin(Math.PI / 18), 0, 2),
                new Matrix(1, 1, 1, 1),
                new Matrix(0, 0, 1, 1),
                new Matrix(-1, 1, 0, -1)
            ];

            for each (var matrix:Matrix in matrices) {
                testMatrix(matrix, "width", 200);
                testMatrix(matrix, "height", 80);
            }

            testContainer("width", 200);
            testContainer("height", 80);

            var video:Video = new Video(100, 100);
            video.rotation = 45;
            var videoBefore:String = describe(video);
            video.width = 200;
            trace("video 100x100 rot 45 width = 200: " + videoBefore + " -> " + describe(video));

            var field:TextField = new TextField();
            field.width = 100;
            field.height = 50;

            for each (var size:Number in [NaN, -10, 0]) {
                field.width = size;
                trace("text field width = " + size + ": width " + field.width + ", height " + field.height);

                field.height = size;
                trace("text field height = " + size + ": width " + field.width + ", height " + field.height);
            }

            trace("Done");
        }

        private function test(w:Number, h:Number, xscale:Number, yscale:Number, rotation:Number, property:String, value:Number):void {
            var shape:Shape = makeRect(w, h);
            shape.scaleX = xscale / 100;
            shape.scaleY = yscale / 100;
            shape.rotation = rotation;

            resize(shape, w + "x" + h + " scale " + xscale + "/" + yscale + " rot " + rotation, property, value);
        }

        private function testMatrix(matrix:Matrix, property:String, value:Number):void {
            var shape:Shape = makeRect(100, 50);
            shape.transform.matrix = matrix;

            resize(shape, "100x50 matrix " + matrix, property, value);
        }

        private function testContainer(property:String, value:Number):void {
            var container:Sprite = new Sprite();
            addChild(container);

            var child:Shape = makeRect(100, 50);
            child.rotation = 45;
            container.addChild(child);
            container.rotation = 30;

            resize(container, "container rot 30 with 100x50 child rot 45", property, value);
        }

        private function makeRect(w:Number, h:Number):Shape {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(0xFF0000);
            shape.graphics.moveTo(0, 0);
            shape.graphics.lineTo(w, 0);
            shape.graphics.lineTo(w, h);
            shape.graphics.lineTo(0, h);
            shape.graphics.endFill();
            addChild(shape);

            return shape;
        }

        private function resize(object:DisplayObject, label:String, property:String, value:Number):void {
            var before:String = describe(object);
            object[property] = value;
            trace(label + " " + property + " = " + value + ": " + before + " -> " + describe(object));
        }

        private function describe(object:DisplayObject):String {
            return "width " + object.width + ", height " + object.height + ", scaleX " + object.scaleX + ", scaleY " + object.scaleY;
        }
    }
}
