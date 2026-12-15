package {
    import flash.display.MovieClip;
    import flash.display.Shape;
    import flash.display.SimpleButton;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.geom.Rectangle;
    import flash.text.TextField;

    public class Test extends MovieClip {
        private var clipped:Sprite = nested(true);
        private var clippedLarger:Sprite = nested(true);
        private var ticks:int = 0;

        public function Test() {
            trySetGrid("off, nested shape", nested(false), new Rectangle(20, 20, 20, 20));
            trySetGrid("nested shape", nested(true), new Rectangle(20, 20, 20, 20));

            var target:Sprite = nested(true);
            target.getChildAt(0).x = 100;
            trySetGrid("nested shape, moved", target, new Rectangle(120, 20, 20, 20));
            trySetGrid("nested shape, moved, its own coordinates", target, new Rectangle(20, 20, 20, 20));

            target = nested(true);
            target.getChildAt(0).scaleX = 2;
            trySetGrid("nested shape, scaled 2x", target, new Rectangle(70, 20, 20, 20));

            target = nested(true);
            target.getChildAt(0).z = 0;
            target.getChildAt(0).x = 100;
            trySetGrid("nested shape, with z, moved", target, new Rectangle(120, 20, 20, 20));

            var text:TextField = new TextField();
            text.width = 60;
            text.height = 60;
            target = button(new Sprite());
            target.addChild(text);
            trySetGrid("text field child", target, new Rectangle(20, 20, 20, 20));

            var state:Shape = square();
            state.x = 100;
            target = button(new Sprite());
            target.addChild(new SimpleButton(state));
            trySetGrid("button child, moved state", target, new Rectangle(120, 20, 20, 20));

            var stroked:Shape = new Shape();
            stroked.graphics.lineStyle(10);
            stroked.graphics.drawRect(0, 0, 60, 60);
            target = button(new Sprite());
            target.addChild(stroked);
            trySetGrid("stroked child, inside the stroke", target, new Rectangle(20, 20, 20, 20));
            trySetGrid("stroked child, over the stroke", target, new Rectangle(-4, 20, 40, 20));

            target = nested(true);
            target.rotation = 30;
            trySetGrid("rotated", target, new Rectangle(20, 20, 20, 20));

            target = new Sprite();
            target.addChild(nested(true));
            trySetGrid("on the child only", target, new Rectangle(20, 20, 20, 20));

            target = nested(true);
            target.buttonMode = false;
            trySetGrid("turned off", target, new Rectangle(20, 20, 20, 20));

            clipped.getChildAt(0).scrollRect = new Rectangle(10, 10, 30, 30);
            addChild(clipped);
            clippedLarger.getChildAt(0).scrollRect = new Rectangle(10, 10, 100, 100);
            addChild(clippedLarger);
            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function onEnterFrame(event:Event):void {
            // A scrollRect only applies once a frame has been drawn.
            if (++ticks < 3) {
                return;
            }

            removeEventListener(Event.ENTER_FRAME, onEnterFrame);
            trySetGrid("nested shape, inside the scrollRect", clipped, new Rectangle(5, 5, 20, 20));
            trySetGrid("nested shape, past the scrollRect", clipped, new Rectangle(35, 35, 20, 20));
            trySetGrid("nested shape, inside the larger scrollRect", clippedLarger, new Rectangle(70, 70, 20, 20));
        }

        private static function button(sprite:Sprite):Sprite {
            sprite.buttonMode = true;
            return sprite;
        }

        private static function square():Shape {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(0x3366CC);
            shape.graphics.drawRect(0, 0, 60, 60);
            return shape;
        }

        private static function nested(buttonMode:Boolean):Sprite {
            var inner:Sprite = new Sprite();
            inner.addChild(square());

            var outer:Sprite = new Sprite();
            outer.addChild(inner);
            outer.buttonMode = buttonMode;
            return outer;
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
