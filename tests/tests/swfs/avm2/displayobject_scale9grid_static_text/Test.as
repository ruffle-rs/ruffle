package {
    import flash.display.DisplayObject;
    import flash.display.MovieClip;
    import flash.display.Sprite;
    import flash.geom.Rectangle;

    public class Test extends MovieClip {
        // The timeline holds a 60x60 StaticText at x = 40.
        public function Test() {
            var text:DisplayObject = getChildAt(0);
            trace(text + " at x=" + text.x + ": " + text.getBounds(text));
            trySetGrid("text itself", text, new Rectangle(20, 20, 20, 20));
            trySetGrid("root with only text", this, new Rectangle(60, 20, 20, 20));

            var holder:Sprite = new Sprite();
            holder.addChild(text);
            trySetGrid("new Sprite with only text", holder, new Rectangle(60, 20, 20, 20));

            holder.graphics.beginFill(0);
            holder.graphics.drawRect(0, 0, 60, 60);
            trySetGrid("60x60 drawing and text, inside the drawing", holder, new Rectangle(20, 20, 20, 20));
            trySetGrid("60x60 drawing and text, reaching into the text", holder, new Rectangle(20, 20, 60, 20));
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
