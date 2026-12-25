package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.geom.Matrix;
    import flash.geom.Point;
    import flash.geom.Rectangle;

    public class Test extends Sprite {
        private var rows:Array = [];

        public function Test() {
            scrolled(0.7, 12);
            scrolled(0.7, 2);
            scrolled(0.1, 12);
            scrolled(0.7, -3);
            scrolled(0.1, -3);
            scrolled(0.025, -7);
            scrolled(1.3, 1);
            scrolled(1.3, 2);
            scrolled(1.3, -7);
            scrolled(0.5, 3);
            scrolled(2.5, -7);
            scrolled(40, 12);
            // Read the positions after a frame has been rendered.
            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function scrolled(scale:Number, scroll:Number):void {
            var child:Sprite = new Sprite();
            child.transform.matrix = new Matrix(scale, 0, 0, scale, 20, 12.05);
            child.scrollRect = new Rectangle(scroll, scroll, 100, 100);
            addChild(child);
            rows.push(["scale " + scale + ", scroll " + scroll, child]);
        }

        private function onEnterFrame(event:Event):void {
            removeEventListener(Event.ENTER_FRAME, onEnterFrame);
            for each (var row:Array in rows) {
                var child:Sprite = row[1];
                trace(row[0] + ": localToGlobal " + child.localToGlobal(new Point(10.35, -4.05)) +
                    ", globalToLocal " + child.globalToLocal(new Point(100.5, 50.25)));
            }
        }
    }
}
