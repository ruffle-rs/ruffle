package {
    import flash.display.Sprite;
    import flash.events.MouseEvent;

    public class Test extends Sprite {
        public function Test() {
            // click-release-outside bug in #23798
            var containerA = new Sprite();
            var containerB = new Sprite();

            var boxA = new Sprite();
            boxA.graphics.beginFill(0xFF0000);
            boxA.graphics.drawRect(0, 0, 100, 100);
            boxA.graphics.endFill();

            var boxB = new Sprite();
            boxB.graphics.beginFill(0x00FF00);
            boxB.graphics.drawRect(0, 0, 100, 100);
            boxB.graphics.endFill();

            containerA.addChild(boxA);
            containerB.addChild(boxB);
            containerB.x = 200;

            addChild(containerA);
            addChild(containerB);

            boxA.addEventListener(MouseEvent.MOUSE_DOWN, function(e) {
                trace("Pressed (" + e.stageX + ", " + e.stageY + ")");
            });
            boxA.addEventListener(MouseEvent.CLICK, function(e) {
                trace("Clicked (" + e.stageX + ", " + e.stageY + ")");
            });
        }
    }
}