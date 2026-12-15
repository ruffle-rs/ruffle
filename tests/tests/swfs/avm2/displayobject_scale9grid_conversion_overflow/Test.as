package {
    import flash.display.MovieClip;
    import flash.display.Sprite;
    import flash.geom.Rectangle;

    public class Test extends MovieClip {
        public function Test() {
            trySetGrid("NaN x", new Rectangle(NaN, 20, 20, 20));
            trySetGrid("Infinity x", new Rectangle(Infinity, 20, 20, 20));
            trySetGrid("-Infinity x", new Rectangle(-Infinity, 20, 20, 20));
            trySetGrid("huge width", new Rectangle(20, 20, 2e8, 20));
        }

        private static function trySetGrid(name:String, grid:Rectangle):void {
            var box:Sprite = new Sprite();
            box.graphics.beginFill(0x3366CC);
            box.graphics.drawRect(0, 0, 60, 60);

            try {
                box.scale9Grid = grid;
                trace(name + ": " + box.scale9Grid);
            } catch (e:Error) {
                trace(name + ": " + e.name + " " + e.errorID + ", kept " + box.scale9Grid);
            }
        }
    }
}
