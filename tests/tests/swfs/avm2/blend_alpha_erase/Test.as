package {
    import flash.display.BitmapData;
    import flash.display.BlendMode;
    import flash.display.DisplayObject;
    import flash.display.Shape;
    import flash.display.Sprite;

    // A child with BlendMode.ALPHA or BlendMode.ERASE in an object with each blend mode, also in a
    // nested object and without a layer around it. BlendMode.SHADER has no shader.
    // Each line has the pixel under the child and one beside it, as alpha, red, green and blue.
    //
    // The stage has a column for each blend mode, with BlendMode.ALPHA in the first row and
    // BlendMode.ERASE in the second. The child covers the left half of the object.
    public class Test extends Sprite {
        private static const MODES:Array = [BlendMode.NORMAL, BlendMode.LAYER, BlendMode.MULTIPLY, BlendMode.SCREEN, BlendMode.LIGHTEN, BlendMode.DARKEN, BlendMode.DIFFERENCE, BlendMode.ADD, BlendMode.SUBTRACT, BlendMode.INVERT, BlendMode.ALPHA, BlendMode.ERASE, BlendMode.OVERLAY, BlendMode.HARDLIGHT, BlendMode.SHADER];

        public function Test() {
            graphics.beginFill(0xC08040);
            graphics.drawRect(0, 0, 150, 20);

            for (var i:int = 0; i < MODES.length * 2; i++) {
                var mode:String = MODES[i >> 1];
                var childMode:String = i % 2 ? BlendMode.ERASE : BlendMode.ALPHA;
                run(childMode + " in " + mode, BlendMode.LAYER, group(mode, child(childMode)));
                run(childMode + " in " + mode + ", nested", BlendMode.LAYER, group(mode, wrap(child(childMode))));
                run(childMode + " in " + mode + ", without a layer", BlendMode.NORMAL, group(mode, child(childMode)));

                var object:Sprite = group(mode, child(childMode));
                object.x = (i >> 1) * 10 + 1;
                object.y = i % 2 * 10 + 1;
                object.scaleX = 2;
                object.scaleY = 4;
                addChild(object);
            }
        }

        private function rect(color:uint, alpha:Number, width:Number):Shape {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(color, alpha);
            shape.graphics.drawRect(0, 0, width, 2);
            return shape;
        }

        private function child(mode:String):Shape {
            var child:Shape = rect(0x000000, 0.4, 2);
            child.blendMode = mode;
            return child;
        }

        private function wrap(object:DisplayObject):Sprite {
            var sprite:Sprite = new Sprite();
            sprite.addChild(object);
            return sprite;
        }

        private function group(mode:String, child:DisplayObject):Sprite {
            var group:Sprite = wrap(rect(0x4080C0, 1, 4));
            group.blendMode = mode;
            group.addChild(child);
            return group;
        }

        private function run(name:String, outerMode:String, group:DisplayObject):void {
            var outer:Sprite = wrap(rect(0xC08040, 1, 4));
            outer.blendMode = outerMode;
            outer.addChild(group);

            var result:BitmapData = new BitmapData(4, 2, true, 0);
            result.draw(wrap(outer));
            trace(name + ": " + pixel(result.getPixel32(1, 1)) + ", beside: " + pixel(result.getPixel32(3, 1)));
        }

        private function pixel(color:uint):String {
            return [color >>> 24, (color >>> 16) & 0xFF, (color >>> 8) & 0xFF, color & 0xFF].join(" ");
        }
    }
}
