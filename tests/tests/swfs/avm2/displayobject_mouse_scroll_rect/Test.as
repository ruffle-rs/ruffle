package {
    import flash.display.Sprite;
    import flash.events.MouseEvent;
    import flash.geom.Matrix;
    import flash.geom.Rectangle;

    public class Test extends Sprite {
        private var children:Array = [];

        public function Test() {
            scrolled(40, 1);
            scrolled(40, 3);
            scrolled(100, 3);
            scrolled(100, -3);
            stage.addEventListener(MouseEvent.MOUSE_MOVE, onMouseMove);
        }

        private function scrolled(scale:Number, scroll:Number):void {
            var parent:Sprite = new Sprite();
            var child:Sprite = new Sprite();
            parent.transform.matrix = new Matrix(scale, 0, 0, scale, 5, 7);
            child.transform.matrix = new Matrix(1 / scale, 0, 0, 1 / scale, 3.35, 4);
            child.scrollRect = new Rectangle(scroll, scroll, 100, 100);
            parent.addChild(child);
            addChild(parent);
            children.push(child);
        }

        private function onMouseMove(event:MouseEvent):void {
            if (stage.mouseX != 333 || stage.mouseY != 222) {
                return;
            }
            stage.removeEventListener(MouseEvent.MOUSE_MOVE, onMouseMove);
            for each (var child:Sprite in children) {
                trace("scale " + child.parent.scaleX + ", scroll " + child.scrollRect.x +
                    ": mouseX " + child.mouseX + ", mouseY " + child.mouseY);
            }
        }
    }
}
