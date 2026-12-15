package {
    import flash.display.DisplayObject;
    import flash.display.MovieClip;
    import flash.display.SimpleButton;
    import flash.display.Sprite;
    import flash.geom.Rectangle;

    public class Test extends MovieClip {
        public function Test() {
            var names:Array = [
                "DefineMorphShape, ratio 0", "DefineMorphShape, ratio 32768", "DefineMorphShape, ratio 65535",
                "DefineMorphShape2, ratio 0", "DefineMorphShape2, ratio 32768", "DefineMorphShape2, ratio 65535",
                "between twips, ratio 49152"
            ];
            var shapes:Array = [];
            for (var i:int = 0; i < names.length; i++) {
                shapes.push(getChildAt(i));
                trace(names[i] + ": " + gridLimits(shapes[i]));
            }

            var clip:MovieClip = MovieClip(getChildAt(names.length));
            clip.gotoAndStop(2);
            trace("ratio changed to 32768 on the timeline: " + gridLimits(clip));

            var halfway:DisplayObject = shapes[4];
            halfway.x = 5;
            var parent:Sprite = new Sprite();
            parent.addChild(halfway);
            trace("child at x = 5, ratio 32768: " + gridLimits(parent));
            parent.buttonMode = true;
            trace("child in button mode, ratio 32768: " + gridLimits(parent));

            var hit:Sprite = new Sprite();
            hit.graphics.beginFill(0);
            hit.graphics.drawRect(0, 0, 10, 10);
            trace("button state, ratio 32768: " + gridLimits(new SimpleButton(halfway, null, null, hit)));
        }

        // Grows a grid around (52, 52) one side at a time, and returns the largest sides in twips.
        private static function gridLimits(target:DisplayObject):String {
            var limits:Array = [];
            for (var side:int = 0; side < 4; side++) {
                var accepted:int = 0;
                var refused:int = 10000;
                while (refused - accepted > 1) {
                    var middle:int = (accepted + refused) / 2;
                    var sides:Array = [1, 1, 1, 1];
                    sides[side] = middle;
                    if (acceptsGrid(target, 1040 - sides[0], 1040 - sides[1], 1040 + sides[2], 1040 + sides[3])) {
                        accepted = middle;
                    } else {
                        refused = middle;
                    }
                }
                limits.push(side < 2 ? 1040 - accepted : 1040 + accepted);
            }
            return "left " + limits[0] + ", top " + limits[1] + ", right " + limits[2] + ", bottom " + limits[3];
        }

        private static function acceptsGrid(target:DisplayObject, left:int, top:int, right:int, bottom:int):Boolean {
            try {
                target.scale9Grid = new Rectangle(left / 20, top / 20, (right - left) / 20, (bottom - top) / 20);
                return true;
            } catch (e:ArgumentError) {
            }
            return false;
        }
    }
}
