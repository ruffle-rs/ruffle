package {
    import flash.display.BitmapData;
    import flash.display.BlendMode;
    import flash.display.DisplayObject;
    import flash.display.Graphics;
    import flash.display.Shape;
    import flash.display.SimpleButton;
    import flash.display.Sprite;
    import flash.geom.ColorTransform;
    import flash.text.TextField;

    // The alpha of an object that has a blend mode and children that overlap
    // is applied once, to the object as a whole. Without a blend mode, without
    // children or with cacheAsBitmap, it is applied to each thing it draws, and
    // the one below shows through the one above. An opaque background is drawn
    // below the object, without its alpha or blend mode.
    // Each line has two pixels, as alpha, red, green and blue.
    public class Test extends Sprite {
        private static const HALF:ColorTransform = new ColorTransform(1, 1, 1, 0.5);
        private static const HALF_AND_RED:ColorTransform = new ColorTransform(1, 1, 1, 0.5, 64);

        public function Test() {
            for each (var mode:String in [BlendMode.NORMAL, BlendMode.LAYER, BlendMode.MULTIPLY]) {
                run(mode + ", children", children(), mode, HALF);
                run(mode + ", children, alpha on the parent", children(), mode, null, HALF);
                run(mode + ", no children", fills(new Sprite()), mode, HALF);
                run(mode + ", shape", fills(new Shape()), mode, HALF);
                run(mode + ", shape and an empty child", withEmptyChild(), mode, HALF);
                run(mode + ", cached children", cached(children()), mode, HALF);
                run(mode + ", button", new SimpleButton(fills(new Shape())), mode, HALF);
                run(mode + ", opaque background", withOpaqueBackground(children()), mode, HALF);
            }

            for each (mode in [BlendMode.LAYER, BlendMode.MULTIPLY]) {
                run(mode + ", text field with a border", textField(), mode, HALF);
                run(mode + ", child with add", withBlendedChild(BlendMode.ADD), mode, HALF);
            }
            run("layer, child with alpha", withBlendedChild(BlendMode.ALPHA), BlendMode.LAYER, HALF);
            run("layer, child with erase", withBlendedChild(BlendMode.ERASE), BlendMode.LAYER, HALF);

            for each (mode in [BlendMode.NORMAL, BlendMode.LAYER, BlendMode.MULTIPLY, BlendMode.SCREEN, BlendMode.LIGHTEN, BlendMode.DARKEN, BlendMode.DIFFERENCE, BlendMode.ADD, BlendMode.SUBTRACT, BlendMode.INVERT, BlendMode.ALPHA, BlendMode.ERASE, BlendMode.OVERLAY, BlendMode.HARDLIGHT]) {
                run(mode + ", over a backdrop", children(), mode, HALF, null, true);
                run(mode + ", over a backdrop, color transform", children(), mode, HALF_AND_RED, null, true);
            }
        }

        private function rect(graphics:Graphics, color:uint, x:Number):void {
            graphics.beginFill(color);
            graphics.drawRect(x, 0, 4, 2);
            graphics.endFill();
        }

        private function fills(object:DisplayObject):DisplayObject {
            var graphics:Graphics = Object(object).graphics;
            rect(graphics, 0x800000, 0);
            rect(graphics, 0x000080, 2);
            return object;
        }

        private function children():Sprite {
            var sprite:Sprite = new Sprite();
            var below:Shape = new Shape();
            rect(below.graphics, 0x800000, 0);
            sprite.addChild(below);
            var above:Shape = new Shape();
            rect(above.graphics, 0x000080, 2);
            sprite.addChild(above);
            return sprite;
        }

        private function withEmptyChild():Sprite {
            var sprite:Sprite = Sprite(fills(new Sprite()));
            sprite.addChild(new Shape());
            return sprite;
        }

        private function withBlendedChild(mode:String):Sprite {
            var sprite:Sprite = children();
            sprite.getChildAt(1).blendMode = mode;
            sprite.getChildAt(1).alpha = 0.5;
            return sprite;
        }

        private function withOpaqueBackground(object:DisplayObject):DisplayObject {
            object.opaqueBackground = 0x00FF00;
            return object;
        }

        private function textField():TextField {
            var field:TextField = new TextField();
            field.y = 1;
            field.width = 5;
            field.height = 5;
            field.background = true;
            field.backgroundColor = 0x800000;
            field.border = true;
            field.borderColor = 0x000080;
            return field;
        }

        private function cached(object:DisplayObject):DisplayObject {
            object.cacheAsBitmap = true;
            return object;
        }

        private function run(name:String, object:DisplayObject, mode:String, own:ColorTransform, onParent:ColorTransform = null, backdrop:Boolean = false):void {
            var layer:Sprite = new Sprite();
            if (backdrop) {
                layer.blendMode = BlendMode.LAYER;
                var back:Shape = new Shape();
                rect(back.graphics, 0x4080C0, 0);
                layer.addChild(back);
            }

            object.blendMode = mode;
            if (own) {
                object.transform.colorTransform = own;
            }
            var parent:Sprite = new Sprite();
            if (onParent) {
                parent.transform.colorTransform = onParent;
            }
            parent.addChild(object);
            layer.addChild(parent);

            var result:BitmapData = new BitmapData(6, 2, true, 0);
            result.draw(layer);
            trace(name + ": " + pixel(result, 1) + ", overlap: " + pixel(result, 3));
        }

        private function pixel(data:BitmapData, x:int):String {
            var color:uint = data.getPixel32(x, 1);
            return (color >>> 24) + " " + ((color >>> 16) & 0xFF) + " " + ((color >>> 8) & 0xFF) + " " + (color & 0xFF);
        }
    }
}
