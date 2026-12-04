package {
    import flash.display.BitmapData;
    import flash.display.BlendMode;
    import flash.display.Shape;
    import flash.display.Sprite;

    // Blend modes where there is nothing under the object: it is drawn as it
    // is, except that INVERT gives white and SUBTRACT black, at the object's
    // alpha. And INVERT over something half transparent, which inverts the
    // color that this has over black.
    //
    // A pixel is compared with the one expected, as the last bits of a
    // blended pixel depend on the renderer, and is only printed if it's off.
    public class Test extends Sprite {
        private static const TOP:uint = 0xC04080;
        private static const BACK:uint = 0x40C020;

        public function Test() {
            var modes:Array = [BlendMode.NORMAL, BlendMode.LAYER, BlendMode.MULTIPLY, BlendMode.SCREEN, BlendMode.LIGHTEN, BlendMode.DARKEN, BlendMode.DIFFERENCE, BlendMode.ADD, BlendMode.SUBTRACT, BlendMode.INVERT, BlendMode.OVERLAY, BlendMode.HARDLIGHT];
            for each (var mode:String in modes) {
                var color:uint = mode == BlendMode.INVERT ? 0xFFFFFF : (mode == BlendMode.SUBTRACT ? 0x000000 : TOP);
                check(mode + ", opaque, over nothing", run(mode, 1, 0), 0xFF000000 | color);
                check(mode + ", half transparent, over nothing", run(mode, 0.5, 0), 0x80000000 | color);
            }
            // BACK at half alpha over black is 0x206010.
            check("invert, opaque, over half transparent", run(BlendMode.INVERT, 1, 0.5), 0xFFDF9FEF);
            check("invert, opaque, over opaque", run(BlendMode.INVERT, 1, 1), 0xFFBF3FDF);
            trace("done");
        }

        private function rect(color:uint, alpha:Number):Shape {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(color, alpha);
            shape.graphics.drawRect(0, 0, 40, 40);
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

            var result:BitmapData = new BitmapData(40, 40, true, 0);
            result.draw(holder);
            return result.getPixel32(20, 20);
        }

        private function check(name:String, pixel:uint, expected:uint):void {
            var close:Boolean = true;
            for (var shift:int = 0; shift < 32; shift += 8) {
                if (Math.abs(int((pixel >>> shift) & 0xFF) - int((expected >>> shift) & 0xFF)) > 4) {
                    close = false;
                }
            }
            trace(name + ": " + (close ? "as expected" : "expected " + expected.toString(16) + ", is " + pixel.toString(16)));
        }
    }
}
