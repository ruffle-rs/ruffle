package {
    import flash.display.BitmapData;
    import flash.display.BlendMode;
    import flash.display.Shape;
    import flash.display.Sprite;

    // Blend modes where there is nothing under the object, and some of them also
    // over something half transparent and something opaque.
    // Each line is the resulting pixel as alpha, red, green and blue.
    public class Test extends Sprite {
        private static const TOP:uint = 0xC04080;
        private static const BACK:uint = 0x40C020;

        public function Test() {
            var modes:Array = [BlendMode.NORMAL, BlendMode.LAYER, BlendMode.MULTIPLY, BlendMode.SCREEN, BlendMode.LIGHTEN, BlendMode.DARKEN, BlendMode.DIFFERENCE, BlendMode.ADD, BlendMode.SUBTRACT, BlendMode.INVERT, BlendMode.OVERLAY, BlendMode.HARDLIGHT];
            for each (var mode:String in modes) {
                print(mode + ", opaque, over nothing", run(mode, 1, 0));
                print(mode + ", half transparent, over nothing", run(mode, 0.5, 0));
            }

            var shaderModes:Array = [BlendMode.MULTIPLY, BlendMode.LIGHTEN, BlendMode.DARKEN, BlendMode.DIFFERENCE, BlendMode.INVERT, BlendMode.OVERLAY, BlendMode.HARDLIGHT];
            for each (mode in shaderModes) {
                print(mode + ", opaque, over half transparent", run(mode, 1, 0.5));
                print(mode + ", half transparent, over half transparent", run(mode, 0.5, 0.5));
                print(mode + ", half transparent, over opaque", run(mode, 0.5, 1));
                print(mode + ", opaque, over opaque", run(mode, 1, 1));
            }
        }

        private function rect(color:uint, alpha:Number):Shape {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(color, alpha);
            shape.graphics.drawRect(0, 0, 2, 2);
            shape.graphics.endFill();
            return shape;
        }

        private function run(mode:String, alpha:Number, backAlpha:Number):uint {
            var holder:Sprite = new Sprite();
            if (backAlpha > 0) {
                holder.addChild(rect(BACK, backAlpha));
            }
            var top:Shape = rect(TOP, alpha);
            top.blendMode = mode;
            holder.addChild(top);

            var result:BitmapData = new BitmapData(2, 2, true, 0);
            result.draw(holder);
            return result.getPixel32(1, 1);
        }

        private function print(name:String, pixel:uint):void {
            trace(name + ": " + (pixel >>> 24) + " " + ((pixel >>> 16) & 0xFF) + " " + ((pixel >>> 8) & 0xFF) + " " + (pixel & 0xFF));
        }
    }
}
