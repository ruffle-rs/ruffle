package {
    import flash.display.Bitmap;
    import flash.display.BitmapData;
    import flash.display.DisplayObject;
    import flash.display.MovieClip;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.geom.Rectangle;

    public class Test extends MovieClip {
        public function Test() {
            var shape:Shape = new Shape();
            square(shape);
            tryBoth("shape child", shape);
            tryBoth("bitmap child", new Bitmap(new BitmapData(60, 60, false, 0x3366CC)));
            var sprite:Sprite = new Sprite();
            square(sprite);
            tryBoth("sprite child", sprite);
        }

        private static function tryBoth(name:String, child:DisplayObject):void {
            child.x = 100;
            var parent:Sprite = new Sprite();
            parent.addChild(child);
            trySetGrid(name + ", grid where it is drawn", parent, new Rectangle(120, 20, 20, 20));
            trySetGrid(name + ", grid in its own coordinates", parent, new Rectangle(20, 20, 20, 20));
        }

        private static function square(target:*):void {
            target.graphics.beginFill(0x3366CC);
            target.graphics.drawRect(0, 0, 60, 60);
        }

        private static function trySetGrid(name:String, target:*, grid:Rectangle):void {
            try {
                target.scale9Grid = grid;
                trace(name + ": " + target.scale9Grid);
            } catch (e:Error) {
                trace(name + ": " + e.name + " " + e.errorID + ", kept " + target.scale9Grid);
            }
        }
    }
}
