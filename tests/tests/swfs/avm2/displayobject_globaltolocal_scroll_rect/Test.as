package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.geom.Matrix;
    import flash.geom.Point;
    import flash.geom.Rectangle;

    public class Test extends Sprite {
        private var rows:Array = [];

        public function Test() {
            scrolled(40, 1, 1, 1, 5);
            scrolled(40, 1, 3, 1, 5);
            scrolled(40, 1, -3, 1, 5);
            scrolled(40, 1, 0.9, 1, 5);
            scrolled(40, 1, 1.1, 1, 5);
            scrolled(100, 1, 3, 1, 3.35);
            scrolled(10000, 1, 7, 1, 5);
            scrolled(0.5, 1, 3, 1, 5);
            scrolled(0.3, 1, 1, 1, 5);
            scrolled(0.1, 1, 7, 1, 3.35);
            scrolled(1.3, 1, 3, 1, 5);
            scrolled(3, 1, 1, 1, 5);
            scrolled(7, 1, -3, 1, 3.35);
            scrolled(40, 4, 1, 1, 5);
            scrolled(2, 0.2, 3, 1, 5);
            scrolled(0.3, 4, 7, 1, 3.35);
            scrolled(40, 1, 1, -1, 5);
            scrolled(1.3, 4, -3, -1, 3.35);
            scrolled(0.1, 0.2, 3, -1, 5);
            parentScrolled(40, 1, 3, 1);
            parentScrolled(40, -3, -7, 1);
            parentScrolled(100, 7, 1, 1);
            parentScrolled(1.3, -3, 3, 1);
            parentScrolled(40, 3, 1, -1);
            parentScrolled(40, -3, 3, -1);
            parentScrolled(7, -3, 1, -1);
            // Read the positions after a frame has been rendered.
            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function scrolled(s1:Number, s2:Number, scroll:Number, mirror:Number, off:Number):void {
            var grandparent:Sprite = new Sprite();
            var parent:Sprite = new Sprite();
            var child:Sprite = new Sprite();
            grandparent.transform.matrix = new Matrix(s1, 0, 0, s1, off, 7);
            parent.transform.matrix = new Matrix(s2, 0, 0, s2, 1.15, off);
            child.transform.matrix = new Matrix(mirror / (s1 * s2), 0, 0, 1 / (s1 * s2), off, 4);
            child.scrollRect = new Rectangle(scroll, scroll, 100, 100);
            parent.addChild(child);
            grandparent.addChild(parent);
            addChild(grandparent);
            rows.push(["s1 " + s1 + ", s2 " + s2 + ", scroll " + scroll + ", mirror " + mirror + ", off " + off, child]);
        }

        private function parentScrolled(s1:Number, parentScroll:Number, scroll:Number, mirror:Number):void {
            var grandparent:Sprite = new Sprite();
            var parent:Sprite = new Sprite();
            var child:Sprite = new Sprite();
            grandparent.transform.matrix = new Matrix(s1, 0, 0, s1, 3.35, 7);
            parent.transform.matrix = new Matrix(mirror / s1, 0, 0, 1 / s1, 1.15, 3.35);
            child.transform.matrix = new Matrix(1, 0, 0, 1, 3.35, 4.05);
            parent.scrollRect = new Rectangle(parentScroll, parentScroll, 100, 100);
            child.scrollRect = new Rectangle(scroll, scroll, 100, 100);
            parent.addChild(child);
            grandparent.addChild(parent);
            addChild(grandparent);
            rows.push(["s1 " + s1 + ", parent scroll " + parentScroll + ", scroll " + scroll + ", mirror " + mirror, child]);
        }

        private function onEnterFrame(event:Event):void {
            removeEventListener(Event.ENTER_FRAME, onEnterFrame);
            for each (var row:Array in rows) {
                var child:Sprite = row[1];
                trace(row[0] + ": localToGlobal " + child.localToGlobal(new Point(0, 0)) +
                    ", globalToLocal " + child.globalToLocal(new Point(100.5, 50.25)) +
                    ", getBounds " + child.getBounds(stage).topLeft);
            }
        }
    }
}
