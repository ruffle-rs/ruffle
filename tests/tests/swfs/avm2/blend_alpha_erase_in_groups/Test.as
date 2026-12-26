package {
    import flash.display.BitmapData;
    import flash.display.BlendMode;
    import flash.display.DisplayObject;
    import flash.display.Shape;
    import flash.display.Sprite;

    // What a child with BlendMode.ALPHA or BlendMode.ERASE takes away from:
    // the nearest object it is in that has a blend mode other than normal.
    // The object with BlendMode.SHADER has no shader.
    // Each line has the pixel under the child and one beside it, as alpha,
    // red, green and blue.
    public class Test extends Sprite {
        public function Test() {
            for each (var childMode:String in [BlendMode.ALPHA, BlendMode.ERASE]) {
                for each (var mode:String in [BlendMode.NORMAL, BlendMode.LAYER, BlendMode.MULTIPLY, BlendMode.SCREEN, BlendMode.LIGHTEN, BlendMode.DARKEN, BlendMode.DIFFERENCE, BlendMode.ADD, BlendMode.SUBTRACT, BlendMode.INVERT, BlendMode.ALPHA, BlendMode.ERASE, BlendMode.OVERLAY, BlendMode.HARDLIGHT, BlendMode.SHADER]) {
                    run(childMode + " in " + mode, BlendMode.LAYER, group(mode, child(childMode)));
                }

                for each (mode in [BlendMode.NORMAL, BlendMode.ADD, BlendMode.MULTIPLY]) {
                    run(childMode + " in " + mode + ", nested", BlendMode.LAYER, group(mode, wrap(child(childMode))));
                    run(childMode + " in " + mode + ", without a layer", BlendMode.NORMAL, group(mode, child(childMode)));
                }
            }
        }

        private function rect(color:uint, alpha:Number, width:Number):Shape {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(color, alpha);
            shape.graphics.drawRect(0, 0, width, 2);
            shape.graphics.endFill();
            return shape;
        }

        private function child(mode:String):Shape {
            var child:Shape = rect(0x000000, 0.5, 2);
            child.blendMode = mode;
            return child;
        }

        private function wrap(object:DisplayObject):Sprite {
            var sprite:Sprite = new Sprite();
            sprite.addChild(object);
            return sprite;
        }

        private function group(mode:String, child:DisplayObject):Sprite {
            var group:Sprite = new Sprite();
            group.blendMode = mode;
            group.addChild(rect(0x4080C0, 1, 4));
            group.addChild(child);
            return group;
        }

        private function run(name:String, outerMode:String, group:DisplayObject):void {
            var outer:Sprite = new Sprite();
            outer.blendMode = outerMode;
            outer.addChild(rect(0xC08040, 1, 4));
            outer.addChild(group);

            var result:BitmapData = new BitmapData(4, 2, true, 0);
            result.draw(wrap(outer));
            trace(name + ": " + pixel(result, 1) + ", beside: " + pixel(result, 3));
        }

        private function pixel(data:BitmapData, x:int):String {
            var color:uint = data.getPixel32(x, 1);
            return (color >>> 24) + " " + ((color >>> 16) & 0xFF) + " " + ((color >>> 8) & 0xFF) + " " + (color & 0xFF);
        }
    }
}
