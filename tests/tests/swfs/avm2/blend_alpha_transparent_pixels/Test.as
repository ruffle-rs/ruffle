package {
    import flash.display.Bitmap;
    import flash.display.BitmapData;
    import flash.display.BlendMode;
    import flash.display.GradientType;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.geom.Matrix;
    import flash.geom.Rectangle;

    // BlendMode.ALPHA and BlendMode.ERASE where the object drawn with them is
    // fully transparent: a pixel it draws with no alpha clears what is under it
    // (ALPHA) just as a nearly transparent one almost does, and a pixel it
    // doesn't draw at all leaves what is under it alone.
    public class Test extends Sprite {
        public function Test() {
            run("alpha", BlendMode.ALPHA);
            run("erase", BlendMode.ERASE);
            trace("done");
        }

        private function run(name:String, mode:String):void {
            var layer:Sprite = new Sprite();
            layer.blendMode = BlendMode.LAYER;

            var back:Shape = new Shape();
            back.graphics.beginFill(0xFF0000);
            back.graphics.drawRect(0, 0, 200, 100);
            back.graphics.endFill();
            layer.addChild(back);

            var top:Sprite = new Sprite();
            top.blendMode = mode;

            var shapes:Shape = new Shape();
            // Half transparent.
            shapes.graphics.beginFill(0x0000FF, 0.5);
            shapes.graphics.drawRect(10, 10, 20, 20);
            shapes.graphics.endFill();
            // Fully transparent.
            shapes.graphics.beginFill(0x0000FF, 0);
            shapes.graphics.drawRect(50, 10, 20, 20);
            shapes.graphics.endFill();
            // A gradient from fully transparent to opaque, transparent for its first half.
            var matrix:Matrix = new Matrix();
            matrix.createGradientBox(80, 20, 0, 10, 50);
            shapes.graphics.beginGradientFill(GradientType.LINEAR, [0x0000FF, 0x0000FF, 0x0000FF], [0, 0, 1], [0, 128, 255], matrix);
            shapes.graphics.drawRect(10, 50, 80, 20);
            shapes.graphics.endFill();
            top.addChild(shapes);

            // A bitmap with fully transparent, half transparent and opaque columns.
            var data:BitmapData = new BitmapData(60, 20, true, 0);
            data.fillRect(new Rectangle(20, 0, 20, 20), 0x800000FF);
            data.fillRect(new Rectangle(40, 0, 20, 20), 0xFF0000FF);
            var bitmap:Bitmap = new Bitmap(data);
            bitmap.x = 110;
            bitmap.y = 10;
            top.addChild(bitmap);

            layer.addChild(top);
            addChild(layer);
            layer.y = name == "alpha" ? 0 : 100;

            var result:BitmapData = new BitmapData(200, 100, true, 0);
            result.draw(layer);

            var points:Array = [
                ["half transparent fill", 20, 20],
                ["fully transparent fill", 60, 20],
                ["between the fills", 40, 20],
                ["below the fills, inside the bounds", 40, 40],
                ["outside the bounds", 100, 90],
                ["gradient, transparent half", 30, 60],
                ["gradient, 3/4 along", 70, 60],
                ["gradient, end", 88, 60],
                ["bitmap, fully transparent", 120, 20],
                ["bitmap, half transparent", 140, 20],
                ["bitmap, opaque", 160, 20],
                ["beside the bitmap", 180, 20]
            ];
            for each (var point:Array in points) {
                // In eighths, as the last bit of a blended pixel depends on the renderer.
                var alpha:uint = result.getPixel32(point[1], point[2]) >>> 24;
                trace(name + ": " + point[0] + ": " + Math.round(alpha / 32) + "/8");
            }
        }
    }
}
