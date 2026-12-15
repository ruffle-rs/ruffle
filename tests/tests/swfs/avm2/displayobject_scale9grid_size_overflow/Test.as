package {
    import flash.display.MovieClip;
    import flash.display.Sprite;
    import flash.geom.Rectangle;

    public class Test extends MovieClip {
        public function Test() {
            trySetGrid("huge negative x, huge width", new Rectangle(-1e8, 0, 2e8, 10));
            trySetGrid("huge negative y, huge height", new Rectangle(0, -1e8, 10, 2e8));
            // The twip range of an int, in pixels.
            trySetGrid("whole twip range", new Rectangle(-107374182, -107374182, 214748364, 214748364));

            trySetGrid("far left, box at 0.4", new Rectangle(-107374182, 20, 107374222, 20), boxAt(0.4, 0));
            trySetGrid("far left, box at 0.45", new Rectangle(-107374182, 20, 107374222, 20), boxAt(0.45, 0));
            trySetGrid("far top, box at 20", new Rectangle(20, -107374182, 20, 107374222), boxAt(0, 20));
            trySetGrid("far right, box at -80", new Rectangle(-60, 20, 107374242, 20), boxAt(-80, 0));
            trySetGrid("far bottom, box at -80", new Rectangle(20, -60, 20, 107374242), boxAt(0, -80));

            trySetGrid("far left and top, empty sprite",
                new Rectangle(-107374182, -107374182, 107374222, 107374222), new Sprite());
            trySetGrid("distant children, near the left one", new Rectangle(-5.9e7, 20, 1e6, 20), distantChildren());
            trySetGrid("distant children, near the right one", new Rectangle(5.8e7, 20, 1e6, 20), distantChildren());
            trySetGrid("distant children, in the middle", new Rectangle(-10, 20, 20, 20), distantChildren());
        }

        private static function boxAt(x:Number, y:Number):Sprite {
            var box:Sprite = new Sprite();
            box.graphics.beginFill(0x3366CC);
            box.graphics.drawRect(x, y, 60, 60);
            return box;
        }

        private static function distantChildren():Sprite {
            var parent:Sprite = new Sprite();
            var left:Sprite = boxAt(0, 0);
            left.x = -6e7;
            parent.addChild(left);
            var right:Sprite = boxAt(0, 0);
            right.x = 6e7;
            parent.addChild(right);
            return parent;
        }

        private static function trySetGrid(name:String, grid:Rectangle, box:Sprite = null):void {
            if (box == null) {
                box = boxAt(0, 0);
            }

            try {
                box.scale9Grid = grid;
                trace(name + ": " + box.scale9Grid);
            } catch (e:Error) {
                trace(name + ": " + e.name + " " + e.errorID + ", kept " + box.scale9Grid);
            }
        }
    }
}
