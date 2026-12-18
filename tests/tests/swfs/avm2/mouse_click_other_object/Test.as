// Pressing the mouse over one sprite and releasing it over another one at
// the same depth in a different parent. Both sprites are created with
// `new Sprite()`. One of them is also clicked normally.
package {
    import flash.display.Sprite;
    import flash.display.StageAlign;
    import flash.display.StageScaleMode;
    import flash.events.MouseEvent;

    public class Test extends Sprite {
        public function Test() {
            stage.scaleMode = StageScaleMode.NO_SCALE;
            stage.align = StageAlign.TOP_LEFT;

            addBox("left", 0);
            addBox("right", 200);

            stage.addEventListener(MouseEvent.CLICK, function(event:MouseEvent):void {
                trace("stage: click on " + event.target.name);
            });

            var done:Sprite = new Sprite();
            done.name = "done";
            done.graphics.beginFill(0x00FF00);
            done.graphics.drawRect(0, 0, 100, 40);
            done.graphics.endFill();
            done.x = 400;
            done.y = 300;
            done.addEventListener(MouseEvent.CLICK, function(event:MouseEvent):void {
                event.stopPropagation();
                trace("Done");
            });
            addChild(done);
        }

        private function addBox(name:String, x:Number):void {
            var parent:Sprite = new Sprite();
            parent.name = name + "Parent";
            parent.x = x;
            addChild(parent);

            var box:Sprite = new Sprite();
            box.name = name;
            box.graphics.beginFill(0xFF0000);
            box.graphics.drawRect(0, 0, 100, 100);
            box.graphics.endFill();
            parent.addChild(box);

            for each (var type:String in [MouseEvent.MOUSE_DOWN, MouseEvent.MOUSE_UP, MouseEvent.CLICK]) {
                box.addEventListener(type, function(event:MouseEvent):void {
                    trace(event.currentTarget.name + ": " + event.type);
                });
            }
        }
    }
}
