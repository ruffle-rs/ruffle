package {
    import flash.display.BitmapData;
    import flash.display.BlendMode;
    import flash.display.Shape;
    import flash.display.Sprite;

    // BitmapData.draw of an object that has a blend mode of its own, with and
    // without a blend mode as an argument. Each line has the pixel under the
    // object's child and one beside it, as alpha, red, green and blue.
    public class Test extends Sprite {
        public function Test() {
            var modes:Array = [BlendMode.NORMAL, BlendMode.LAYER, BlendMode.MULTIPLY, BlendMode.ADD, BlendMode.ALPHA, BlendMode.ERASE];
            for each (var own:String in modes) {
                run(own, BlendMode.NORMAL, null);
                for each (var argument:String in modes) {
                    run(own, BlendMode.NORMAL, argument);
                }
                run(own, BlendMode.ALPHA, null);
                run(own, BlendMode.ERASE, null);
            }
        }

        private function rect(color:uint, alpha:Number, width:Number):Shape {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(color, alpha);
            shape.graphics.drawRect(0, 0, width, 2);
            shape.graphics.endFill();
            return shape;
        }

        private function run(own:String, childMode:String, argument:String):void {
            var child:Shape = rect(0x102030, 0.5, 2);
            child.blendMode = childMode;
            var object:Sprite = new Sprite();
            object.blendMode = own;
            object.addChild(rect(0x4080C0, 0.75, 4));
            object.addChild(child);

            var result:BitmapData = new BitmapData(4, 2, true, 0xFFC08040);
            result.draw(object, null, null, argument);
            trace(own + " with a child in " + childMode + ", drawn with " + argument + ": " + pixel(result, 1) + ", beside: " + pixel(result, 3));
        }

        private function pixel(data:BitmapData, x:int):String {
            var color:uint = data.getPixel32(x, 1);
            return (color >>> 24) + " " + ((color >>> 16) & 0xFF) + " " + ((color >>> 8) & 0xFF) + " " + (color & 0xFF);
        }
    }
}
