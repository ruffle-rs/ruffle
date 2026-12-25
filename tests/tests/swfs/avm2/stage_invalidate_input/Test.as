package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.KeyboardEvent;
    import flash.events.MouseEvent;

    // Where Event.RENDER lands when the stage is invalidated in mouse and
    // keyboard events, with and without updateAfterEvent.
    //
    // Click the square four times, then twice within one frame, and then press
    // a key twice. The frames are
    // long, so that a button or key can be pressed and released within one.
    public class Test extends Sprite {
        private static const INVALIDATE:int = 1;
        private static const UPDATE:int = 2;
        private static const BOTH:int = 3;

        private var steps:Array = [
            {mouseDown: BOTH, mouseUp: BOTH, click: BOTH},
            {mouseDown: INVALIDATE, mouseUp: INVALIDATE, click: UPDATE},
            {mouseDown: UPDATE, mouseUp: UPDATE, click: INVALIDATE},
            {mouseDown: 0, mouseUp: INVALIDATE, click: 0},
            {mouseDown: 0, mouseUp: 0, click: INVALIDATE},
            {mouseDown: 0, mouseUp: 0, click: 0},
            {keyDown: BOTH, keyUp: BOTH},
            {keyDown: INVALIDATE, keyUp: 0}
        ];
        private var waiting:Boolean = false;

        public function Test() {
            stage.frameRate = 2;

            var square:Sprite = new Sprite();
            square.graphics.beginFill(0xFF0000);
            square.graphics.drawRect(0, 0, 100, 100);
            addChild(square);

            square.addEventListener(MouseEvent.MOUSE_DOWN, onInput);
            square.addEventListener(MouseEvent.MOUSE_UP, onInput);
            square.addEventListener(MouseEvent.CLICK, onInput);
            stage.addEventListener(KeyboardEvent.KEY_DOWN, onInput);
            stage.addEventListener(KeyboardEvent.KEY_UP, onInput);
            stage.addEventListener(Event.ENTER_FRAME, onEnterFrame);
            stage.addEventListener(Event.RENDER, onRender);
        }

        private function onInput(e:Event):void {
            if (steps.length == 0) {
                return;
            }
            var action:int = steps[0][e.type];
            trace(e.type + (action & INVALIDATE ? ", invalidate" : "") + (action & UPDATE ? ", updateAfterEvent" : ""));
            if (action & INVALIDATE) {
                stage.invalidate();
            }
            if (action & UPDATE) {
                Object(e).updateAfterEvent();
            }
            if (e.type == MouseEvent.CLICK || e.type == KeyboardEvent.KEY_UP) {
                steps.shift();
                waiting = true;
            }
        }

        private function onEnterFrame(e:Event):void {
            if (waiting) {
                waiting = false;
                trace("next frame");
            } else if (steps.length == 0) {
                stage.removeEventListener(Event.ENTER_FRAME, onEnterFrame);
                trace("done");
            }
        }

        private function onRender(e:Event):void {
            trace("   render");
        }
    }
}
