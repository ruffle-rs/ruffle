package {
    import flash.display.DisplayObject;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.MouseEvent;
    import flash.text.TextField;

    // Where Event.RENDER lands when every mouse and keyboard event invalidates the stage, first
    // with updateAfterEvent and then without. Each line is a frame and everything until the next.
    //
    // Do this, each step in a frame of its own (4 seconds):
    // - move the mouse onto the red square, turn the wheel, click with the right button, press a key
    // - double click
    // - move onto the text field
    // - the first two steps again
    // - move to the text field, within it, onto the green square and within that
    // - press there, drag to the text field, within it and back, release
    // - move to the text field, press, drag onto the green square, within it and back, release
    // - move within the green square, press, drag below it, release
    // - press there, drag onto the green square, release
    // - click the blue square
    // - move below the green square and then onto it
    public class Test extends Sprite {
        private var line:Array = [];
        private var update:Boolean = true;
        private var green:Sprite;
        private var blue:Sprite;

        public function Test() {
            stage.frameRate = 0.25;

            var red:Sprite = addSquare(0, 0xFF0000);
            red.doubleClickEnabled = true;
            listen(red, ["mouseOver", "rollOver", "mouseOut", "rollOut"], onInput);
            var text:TextField = new TextField();
            text.x = 50;
            text.width = text.height = 50;
            text.border = true;
            addChild(text);
            green = addSquare(100, 0x00FF00);
            blue = addSquare(150, 0x0000FF);
            blue.addEventListener(MouseEvent.MOUSE_DOWN, function(e:Event):void {
                removeChild(blue);
            });

            listen(stage, ["mouseMove", "mouseWheel", "mouseDown", "mouseUp", "click", "doubleClick", "releaseOutside",
                "rightMouseDown", "rightMouseUp", "rightClick", "keyDown", "keyUp"], onInput);
            stage.addEventListener(Event.RENDER, onRender);
            stage.addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function addSquare(x:int, color:uint):Sprite {
            var square:Sprite = new Sprite();
            square.graphics.beginFill(color);
            square.graphics.drawRect(x, 0, 50, 50);
            addChild(square);
            return square;
        }

        private function listen(object:DisplayObject, types:Array, listener:Function):void {
            for each (var type:String in types) {
                object.addEventListener(type, listener);
            }
        }

        private function onInput(e:Event):void {
            line.push(e.type);
            stage.invalidate();
            if (update) {
                Object(e).updateAfterEvent();
            }
            if (e.type == MouseEvent.ROLL_OUT) {
                update = false;
            }
        }

        private function onRender(e:Event):void {
            line.push("RENDER");
            // The green square goes away once the mouse has left the place of the blue one.
            if (!blue.parent && green.parent && mouseX < 150) {
                removeChild(green);
            }
        }

        private function onEnterFrame(e:Event):void {
            if (line.length > 0) {
                trace(line.join(", "));
            }
            line = [];
        }
    }
}
