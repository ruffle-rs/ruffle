package {
    import flash.display.Sprite;
    import flash.events.EventDispatcher;
    import flash.events.MouseEvent;

    // Tests stage coordinates of mouse events created by scripts for local
    // coordinates which aren't finite, or don't fit in the range of positions
    // on the stage.
    //
    // Stage coordinates are calculated from local coordinates and the target,
    // so every pair of values is used with an event which wasn't dispatched,
    // and with events dispatched to: a target which swaps the axes, the stage,
    // and an object which isn't displayed.
    public class Test extends Sprite {
        private static const VALUES:Array = [
            0, -1.26, 3.33, NaN, Infinity, -Infinity, 1e10, -1e10
        ];

        public function Test() {
            var rotated:Sprite = new Sprite();
            rotated.x = 10;
            rotated.y = 20;
            rotated.rotation = 90;
            addChild(rotated);

            testTarget("not dispatched", null);
            testTarget("rotated sprite", rotated);
            testTarget("stage", stage);
            testTarget("not a display object", new EventDispatcher());
            trace("// Done");
        }

        private static function testTarget(label:String, target:EventDispatcher):void {
            trace("// target: " + label);
            for each (var x:Number in VALUES) {
                for each (var y:Number in VALUES) {
                    var event:MouseEvent = new MouseEvent("custom", false, false, x, y);
                    if (target == null) {
                        traceEvent(event);
                    } else {
                        target.addEventListener(event.type, traceEvent);
                        target.dispatchEvent(event);
                        target.removeEventListener(event.type, traceEvent);
                    }
                }
            }
        }

        private static function traceEvent(event:MouseEvent):void {
            trace("local " + event.localX + ", " + event.localY
                    + " -> stage " + event.stageX + ", " + event.stageY);
        }
    }
}
