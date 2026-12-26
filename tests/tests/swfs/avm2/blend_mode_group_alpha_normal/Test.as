package {
    import flash.display.BitmapData;
    import flash.display.DisplayObject;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.filters.ColorMatrixFilter;
    import flash.geom.ColorTransform;
    import flash.text.TextField;

    // Objects without a blend mode that draw two things which overlap, with a color transform.
    // Each line has a pixel of the first thing and one where they overlap, as alpha, red, green
    // and blue.
    public class Test extends Sprite {
        public function Test() {
            // Both pixels are on the border at the top, which is over the background.
            var field:TextField = new TextField();
            field.y = 1;
            field.width = field.height = 5;
            field.background = field.border = true;
            field.backgroundColor = 0x800000;
            field.borderColor = 0x000080;
            run("text field with a border", field);

            var filtered:Sprite = new Sprite();
            filtered.addChild(rect(0x800000, 0));
            filtered.addChild(rect(0x000080, 2));
            filtered.filters = [new ColorMatrixFilter()];
            run("children and a filter", filtered);
        }

        private function rect(color:uint, x:Number):Shape {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(color);
            shape.graphics.drawRect(x, 0, 4, 2);
            return shape;
        }

        private function run(name:String, object:DisplayObject):void {
            object.transform.colorTransform = new ColorTransform(1, 1, 1, 0.5, 64);
            var parent:Sprite = new Sprite();
            parent.addChild(object);
            var result:BitmapData = new BitmapData(6, 2, true, 0xFF4080C0);
            result.draw(parent);
            trace(name + ": " + pixel(result.getPixel32(1, 1)) + ", overlap: " + pixel(result.getPixel32(3, 1)));
        }

        private function pixel(color:uint):String {
            return [color >>> 24, (color >>> 16) & 0xFF, (color >>> 8) & 0xFF, color & 0xFF].join(" ");
        }
    }
}
