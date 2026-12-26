package {
    import flash.display.BitmapData;
    import flash.display.BlendMode;
    import flash.display.DisplayObject;
    import flash.display.Graphics;
    import flash.display.Shader;
    import flash.display.Shape;
    import flash.display.SimpleButton;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.filters.ColorMatrixFilter;
    import flash.geom.ColorTransform;
    import flash.net.URLLoader;
    import flash.net.URLRequest;
    import flash.text.TextField;

    // Objects that draw two things which overlap, with each blend mode and a color transform, over
    // a backdrop in a layer. Each line has a pixel of the first thing and one where they overlap,
    // as alpha, red, green and blue. BlendMode.SHADER has no shader, except in the last lines.
    //
    // The stage has a column for each blend mode, with children in the first row and children and
    // a filter in the second.
    public class Test extends Sprite {
        private static const MODES:Array = [BlendMode.NORMAL, BlendMode.LAYER, BlendMode.MULTIPLY, BlendMode.SCREEN, BlendMode.LIGHTEN, BlendMode.DARKEN, BlendMode.DIFFERENCE, BlendMode.ADD, BlendMode.SUBTRACT, BlendMode.INVERT, BlendMode.ALPHA, BlendMode.ERASE, BlendMode.OVERLAY, BlendMode.HARDLIGHT, BlendMode.SHADER];
        private static const HALF_AND_RED:ColorTransform = new ColorTransform(1, 1, 1, 0.5, 64);

        public function Test() {
            // Two glyphs, see test.swfasm.
            var text:DisplayObject = getChildAt(0);
            for (var i:int = 0; i < MODES.length; i++) {
                var mode:String = MODES[i];
                run(mode + ", children", children(), mode);
                run(mode + ", children, color transform on the parent", children(), mode, HALF_AND_RED, true);
                run(mode + ", no children", fills(new Sprite()), mode);
                run(mode + ", shape", fills(new Shape()), mode);
                run(mode + ", shape and an empty child", withChild(fills(new Sprite()), new Shape()), mode);
                run(mode + ", static text", text, mode);
                run(mode + ", cached children", withProperty(children(), "cacheAsBitmap", true), mode);
                run(mode + ", button", new SimpleButton(fills(new Shape())), mode);
                run(mode + ", opaque background", withProperty(children(), "opaqueBackground", 0x00FF00), mode);
                run(mode + ", child with add", children(BlendMode.ADD), mode);
                if (mode != BlendMode.NORMAL) {
                    run(mode + ", text field with a border", textField(), mode);
                    run(mode + ", children and a filter", filtered(children()), mode);
                }
                if (mode != BlendMode.SHADER) {
                    var result:BitmapData = new BitmapData(6, 2, true, 0xFF4080C0);
                    result.draw(children(), null, HALF_AND_RED, mode);
                    print(mode + ", as arguments", result);
                }
                addToStage(children(), mode, i * 10, 0);
                addToStage(filtered(children()), mode, i * 10, 10);
            }
            run("layer, child with alpha", children(BlendMode.ALPHA), BlendMode.LAYER);
            run("layer, child with erase", children(BlendMode.ERASE), BlendMode.LAYER);

            graphics.beginFill(0x4080C0);
            graphics.drawRect(0, 0, 150, 20);

            var loader:URLLoader = new URLLoader();
            loader.dataFormat = "binary";
            loader.addEventListener(Event.COMPLETE, onShaderLoaded);
            loader.load(new URLRequest("LumaLighten.pbj"));
        }

        // The shader takes the lighter one of the object and the backdrop.
        private function onShaderLoaded(e:Event):void {
            var shader:Shader = new Shader(e.target.data);
            run("blend shader", withProperty(children(), "blendShader", shader), null, new ColorTransform());
            run("blend shader, more green", withProperty(children(), "blendShader", shader), null, new ColorTransform(1, 1, 1, 1, 0, 200));
        }

        private function fills(object:Object):* {
            rect(object.graphics, 0x800000, 0);
            rect(object.graphics, 0x000080, 2);
            return object;
        }

        private function rect(graphics:Graphics, color:uint, x:Number):void {
            graphics.beginFill(color);
            graphics.drawRect(x, 0, 4, 2);
            graphics.endFill();
        }

        private function children(mode:String = "normal"):Sprite {
            var below:Shape = new Shape();
            rect(below.graphics, 0x800000, 0);
            var above:Shape = new Shape();
            rect(above.graphics, 0x000080, 2);
            above.blendMode = mode;
            above.alpha = mode == "normal" ? 1 : 0.5;
            return withChild(withChild(new Sprite(), below), above);
        }

        private function withChild(sprite:Sprite, child:DisplayObject):Sprite {
            sprite.addChild(child);
            return sprite;
        }

        private function withProperty(object:DisplayObject, name:String, value:*):DisplayObject {
            object[name] = value;
            return object;
        }

        private function filtered(object:DisplayObject):DisplayObject {
            return withProperty(object, "filters", [new ColorMatrixFilter()]);
        }

        // Both pixels are on the border at the top, which is over the background.
        private function textField():TextField {
            var field:TextField = new TextField();
            field.y = 1;
            field.width = field.height = 5;
            field.background = field.border = true;
            field.backgroundColor = 0x800000;
            field.borderColor = 0x000080;
            return field;
        }

        private function addToStage(object:DisplayObject, mode:String, x:Number, y:Number):void {
            object.blendMode = mode;
            object.alpha = 0.5;
            object.x = x;
            object.y = y;
            object.scaleX = 1.5;
            object.scaleY = 4;
            addChild(object);
        }

        private function run(name:String, object:DisplayObject, mode:String, transform:ColorTransform = null, onParent:Boolean = false):void {
            if (mode) {
                object.blendMode = mode;
            }
            var parent:Sprite = withChild(new Sprite(), object);
            (onParent ? parent : object).transform.colorTransform = transform || HALF_AND_RED;
            var back:Shape = new Shape();
            rect(back.graphics, 0x4080C0, 0);
            var layer:Sprite = withChild(withChild(new Sprite(), back), parent);
            layer.blendMode = BlendMode.LAYER;

            var result:BitmapData = new BitmapData(6, 2, true, 0);
            result.draw(layer);
            print(name, result);
        }

        private function print(name:String, data:BitmapData):void {
            trace(name + ": " + pixel(data.getPixel32(1, 1)) + ", overlap: " + pixel(data.getPixel32(3, 1)));
        }

        private function pixel(color:uint):String {
            return [color >>> 24, (color >>> 16) & 0xFF, (color >>> 8) & 0xFF, color & 0xFF].join(" ");
        }
    }
}
