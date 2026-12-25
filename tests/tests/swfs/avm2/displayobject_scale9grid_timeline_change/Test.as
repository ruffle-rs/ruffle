package {
    import flash.display.MovieClip;
    import flash.display.Sprite;
    import flash.geom.Rectangle;

    public class Test extends MovieClip {
        public function Test() {
            var clip:MovieClip = MovieClip(getChildAt(0));
            var sprites:Array = [];
            for (var i:int = 0; i < 4; i++) {
                var sprite:Sprite = Sprite(clip.getChildAt(i));
                sprite.graphics.beginFill(0x3366CC);
                sprite.graphics.drawRect(0, 0, 60, 60);
                sprites.push(sprite);
            }

            trySetGrid("accepted", sprites[1], new Rectangle(20, 20, 20, 20));
            trySetGrid("refused", sprites[2], new Rectangle(70, 70, 20, 20));
            trySetGrid("null", sprites[3], null);

            clip.gotoAndStop(2);
            trace("no grid set, x on frame 2: " + sprites[0].x);
            trace("accepted grid, x on frame 2: " + sprites[1].x);
            trace("refused grid, x on frame 2: " + sprites[2].x);
            trace("null grid, x on frame 2: " + sprites[3].x);
        }

        private static function trySetGrid(name:String, target:Sprite, grid:Rectangle):void {
            try {
                target.scale9Grid = grid;
                trace(name + ": " + target.scale9Grid);
            } catch (e:Error) {
                trace(name + ": " + e.name + " " + e.errorID + ", kept " + target.scale9Grid);
            }
        }
    }
}
