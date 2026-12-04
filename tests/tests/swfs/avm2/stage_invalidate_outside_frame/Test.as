package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.TimerEvent;
    import flash.utils.Timer;
    import flash.utils.setTimeout;

    // Where Event.RENDER lands when the stage is invalidated in a frame and
    // when it is invalidated in a timer, between two frames.
    public class Test extends Sprite {
        // Long frames, so that every timer runs well before the next one.
        private static const FRAME_RATE:int = 5;
        private static const DELAY:int = 60;

        private var frame:int = 0;
        private var finished:Boolean = false;

        public function Test() {
            stage.frameRate = FRAME_RATE;
            stage.addEventListener(Event.ENTER_FRAME, onEnterFrame);
            stage.addEventListener(Event.EXIT_FRAME, onExitFrame);
            stage.addEventListener(Event.RENDER, onRender);
        }

        private function onEnterFrame(e:Event):void {
            if (finished) {
                return;
            }
            frame++;
            if (frame == 13) {
                finished = true;
                trace("done");
                return;
            }
            trace("enterFrame " + frame);
            if (frame <= 3) {
                trace("  invalidate in enterFrame");
                stage.invalidate();
            } else if (frame <= 6) {
                setTimeout(onTimeout, DELAY);
            } else if (frame <= 9) {
                var timer:Timer = new Timer(DELAY, 1);
                timer.addEventListener(TimerEvent.TIMER, onTimer);
                timer.start();
            } else {
                trace("  invalidate in enterFrame, with a timer due");
                stage.invalidate();
                setTimeout(onPlainTimeout, DELAY);
            }
        }

        private function onExitFrame(e:Event):void {
            if (frame > 0 && !finished) {
                trace("exitFrame " + frame);
            }
        }

        private function onRender(e:Event):void {
            if (!finished) {
                trace("RENDER");
            }
        }

        private function onTimeout():void {
            trace("timeout: invalidate");
            stage.invalidate();
        }

        private function onPlainTimeout():void {
            trace("timeout");
        }

        private function onTimer(e:TimerEvent):void {
            trace("timer: invalidate and updateAfterEvent");
            stage.invalidate();
            e.updateAfterEvent();
        }
    }
}
