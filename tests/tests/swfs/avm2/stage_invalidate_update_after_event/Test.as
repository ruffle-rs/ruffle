package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.TimerEvent;
    import flash.utils.Timer;
    import flash.utils.setTimeout;

    // Where Event.RENDER lands when the stage is invalidated between two
    // frames, with and without updateAfterEvent.
    public class Test extends Sprite {
        private static const FIRST:int = 3;

        private var frame:int = 0;

        public function Test() {
            // Long frames, so that every timer runs well before the next one.
            stage.frameRate = 5;
            stage.addEventListener(Event.ENTER_FRAME, onEvent);
            stage.addEventListener(Event.EXIT_FRAME, onEvent);
            stage.addEventListener(Event.RENDER, onEvent);
        }

        private function onEvent(e:Event):void {
            if (e.type == Event.ENTER_FRAME) {
                frame++;
            }
            if (frame < FIRST || frame > FIRST + 10) {
                return;
            }
            if (frame == FIRST + 10) {
                frame++;
                trace("done");
                return;
            }
            trace((frame - FIRST) + ": " + e.type);
            if (e.type != Event.EXIT_FRAME) {
                return;
            }

            switch (frame - FIRST) {
                case 0:
                    startTimer(60, "invalidate", true, false);
                    break;
                case 2:
                    startTimer(60, "invalidate, updateAfterEvent", true, true);
                    startTimer(60, "again", true, true);
                    break;
                case 3:
                    startTimer(50, "invalidate", true, false);
                    startTimer(110, "updateAfterEvent", false, true);
                    break;
                case 4:
                    startTimer(60, "updateAfterEvent, not invalidated", false, true);
                    break;
                case 5:
                    startTimer(60, "invalidate, updateAfterEvent", true, true, true, true);
                    break;
                case 7:
                    startTimer(50, "nothing", false, false, false, true);
                    startTimer(110, "invalidate", true, false);
                    break;
                case 8:
                    trace("   updateAfterEvent in a frame");
                    new TimerEvent(TimerEvent.TIMER).updateAfterEvent();
                    startTimer(60, "invalidate", true, false);
                    break;
                case 9:
                    setTimeout(onTimeout, 60);
                    break;
            }
        }

        private function startTimer(delay:int, name:String, invalidate:Boolean, update:Boolean,
                                    invalidateComplete:Boolean = false, updateComplete:Boolean = false):void {
            var timer:Timer = new Timer(delay, 1);
            timer.addEventListener(TimerEvent.TIMER, function(e:TimerEvent):void {
                trace("   timer: " + name);
                run(e, invalidate, update);
            });
            if (invalidateComplete || updateComplete) {
                timer.addEventListener(TimerEvent.TIMER_COMPLETE, function(e:TimerEvent):void {
                    trace("   timerComplete");
                    run(e, invalidateComplete, updateComplete);
                });
            }
            timer.start();
        }

        private function onTimeout():void {
            trace("   timeout: invalidate, updateAfterEvent");
            run(new TimerEvent(TimerEvent.TIMER), true, true);
        }

        private function run(e:TimerEvent, invalidate:Boolean, update:Boolean):void {
            if (invalidate) {
                stage.invalidate();
            }
            if (update) {
                e.updateAfterEvent();
            }
            trace("   timer end");
        }
    }
}
