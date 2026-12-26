package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.TimerEvent;
    import flash.utils.Timer;
    import flash.utils.setTimeout;

    // Where Event.RENDER lands when the stage is invalidated in the events of a frame, and in
    // timers between two frames, with and without updateAfterEvent. Each line is a frame and
    // everything until the next one. Then, how many frames get a RENDER at a frame rate that's
    // too high to draw them all.
    public class Test extends Sprite {
        private static const INVALIDATE:int = 1;
        private static const UPDATE:int = 2;
        private static const BOTH:int = 3;

        // What to do in each event, one entry per frame.
        private static const STEPS:Array = [
            {frameConstructed: INVALIDATE, timers: [0]},
            {exitFrame: INVALIDATE, timers: [0]},
            {enterFrame: INVALIDATE, render: INVALIDATE, timers: [0]},
            {timers: [INVALIDATE]},
            {timers: [BOTH, BOTH]},
            {timers: [INVALIDATE, UPDATE]},
            {timers: [UPDATE, INVALIDATE]},
            {exitFrame: UPDATE, timers: [INVALIDATE]},
            {timers: [0], timerComplete: BOTH},
            {timers: [INVALIDATE]},
            {timeout: BOTH},
            {enterFrame: BOTH}
        ];

        // The first frames are skipped, since the player is still starting up.
        private var frame:int = -10;
        private var line:Array = [];
        private var renders:int = 0;

        public function Test() {
            stage.frameRate = 12;
            for each (var type:String in [Event.ENTER_FRAME, Event.FRAME_CONSTRUCTED, Event.EXIT_FRAME, Event.RENDER]) {
                stage.addEventListener(type, onEvent);
            }
        }

        private function onEvent(e:Event):void {
            if (e.type == Event.ENTER_FRAME) {
                if (line.length > 0) {
                    trace(line.join(", "));
                }
                line = [];
                frame++;
            }
            if (frame >= 0 && frame < STEPS.length) {
                run(e.type, STEPS[frame][e.type]);
                if (e.type == Event.EXIT_FRAME) {
                    startTimers(STEPS[frame]);
                }
            } else if (frame >= STEPS.length) {
                countRenders(e);
            }
        }

        private function startTimers(step:Object):void {
            for (var i:int = 0; step.timers && i < step.timers.length; i++) {
                startTimer(20 + i * 25, step.timers[i], step.timerComplete);
            }
            if (step.timeout) {
                setTimeout(run, 20, "timeout", step.timeout);
            }
        }

        private function startTimer(delay:int, action:int, completeAction:int):void {
            var timer:Timer = new Timer(delay, 1);
            timer.addEventListener(TimerEvent.TIMER, function(e:Event):void {
                run(e.type, action);
            });
            timer.addEventListener(TimerEvent.TIMER_COMPLETE, function(e:Event):void {
                run(e.type, completeAction);
            });
            timer.start();
        }

        private function run(name:String, action:int):void {
            line.push(name + ["", " (invalidate)", " (update)", " (invalidate, update)"][action]);
            if (action & INVALIDATE) {
                stage.invalidate();
            }
            if (action & UPDATE) {
                new TimerEvent(TimerEvent.TIMER).updateAfterEvent();
            }
        }

        private function countRenders(e:Event):void {
            stage.frameRate = 1000;
            if (e.type == Event.RENDER) {
                renders++;
            } else if (e.type == Event.ENTER_FRAME) {
                if (frame == STEPS.length + 50) {
                    trace(renders + " renders in 50 frames");
                } else if (frame < STEPS.length + 50) {
                    stage.invalidate();
                }
            }
        }
    }
}
