package {
    import flash.display.BitmapData;
    import flash.display.BlendMode;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.geom.ColorTransform;

    // The alpha of an object that has a blend mode and children that overlap
    // is applied once, to the object as a whole. Without a blend mode it is
    // applied to each child, and the one below shows through the one above.
    public class Test extends Sprite {
        public function Test() {
            for each (var mode:String in [BlendMode.NORMAL, BlendMode.LAYER, BlendMode.MULTIPLY, BlendMode.SCREEN, BlendMode.ADD, BlendMode.DARKEN, BlendMode.ALPHA, BlendMode.ERASE]) {
                run(mode, false, false);
            }
            run(BlendMode.LAYER, true, false);
            run(BlendMode.NORMAL, true, false);
            run(BlendMode.LAYER, false, true);
            run(BlendMode.NORMAL, false, true);
            trace("done");
        }

        private function rect(color:uint, x:Number):Shape {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(color);
            shape.graphics.drawRect(x, 0, 60, 40);
            shape.graphics.endFill();
            return shape;
        }

        // alphaOnParent: the alpha is on the parent of the object with the blend mode.
        // offset: the alpha comes from a color transform that also adds to red.
        private function run(mode:String, alphaOnParent:Boolean, offset:Boolean):void {
            var holder:Sprite = new Sprite();
            var back:Shape = new Shape();
            if (mode == BlendMode.ALPHA || mode == BlendMode.ERASE) {
                holder.blendMode = BlendMode.LAYER;
                back.graphics.beginFill(0x00FF00);
                back.graphics.drawRect(0, 0, 100, 40);
                back.graphics.endFill();
                holder.addChild(back);
            }
            var parent:Sprite = new Sprite();
            var group:Sprite = new Sprite();
            group.blendMode = mode;
            group.addChild(rect(0x800000, 0));
            group.addChild(rect(0x000080, 40));
            if (offset) {
                group.transform.colorTransform = new ColorTransform(1, 1, 1, 0.5, 64, 0, 0, 0);
            } else if (alphaOnParent) {
                parent.alpha = 0.5;
            } else {
                group.alpha = 0.5;
            }
            parent.addChild(group);
            holder.addChild(parent);

            var result:BitmapData = new BitmapData(100, 40, true, 0);
            result.draw(holder);
            // In eighths, as the last bit of a blended pixel depends on the renderer.
            var points:Object = {"one child": 20, "where they overlap": 50};
            var line:String = mode + (alphaOnParent ? ", alpha on the parent" : "") + (offset ? ", color transform" : "") + ":";
            for each (var where:String in ["one child", "where they overlap"]) {
                var pixel:uint = result.getPixel32(points[where], 20);
                line += " " + where + " " + [pixel >>> 24, (pixel >> 16) & 0xFF, (pixel >> 8) & 0xFF, pixel & 0xFF].map(function(v:uint, i:int, a:Array):String {
                    return String(Math.round(v / 32));
                }).join("/");
            }
            trace(line);
        }
    }
}
