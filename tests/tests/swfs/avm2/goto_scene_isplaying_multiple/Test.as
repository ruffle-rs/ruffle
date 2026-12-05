package {
    import flash.display.MovieClip;
    import flash.events.Event;

    // Tests currentScene, currentFrame and isPlaying of a main timeline with
    // three scenes, A (frames 1-2), B (frame 3) and C (frames 4-5), around
    // nextScene() and prevScene() calls.
    //
    // Each case stops the main timeline on one of its five frames, calls
    // stop() and then nextScene() or prevScene(). The calls are made in three
    // places: an enterFrame handler, the main timeline's own frame script for
    // that frame (reached by playing into it), and the frame script of a child
    // clip.
    //
    // The state is traced after stop(), after the scene call, in each main
    // timeline frame script and at each enterFrame until the case ends. Frame
    // scripts that run while a case is being set up are not traced.
    public class Test extends MovieClip {
        private static const SCENE_NAMES:Array = ["A", "A", "B", "C", "C"];
        private static const SCENE_FRAMES:Array = [1, 2, 1, 1, 2];

        public var childCase:Object = null;

        private var cases:Array = [];
        private var caseIndex:int = -1;
        private var caseTick:int = 0;
        private var caseLength:int = 0;
        private var pending:Object = null;
        private var tracing:Boolean = false;
        private var done:Boolean = false;

        public function Test() {
            addFrameScript(0, onFrame, 1, onFrame, 2, onFrame, 3, onFrame, 4, onFrame);

            for each (var place:String in ["enterFrame", "frame script", "child frame script"]) {
                for each (var method:String in ["nextScene", "prevScene"]) {
                    for (var frame:int = 1; frame <= 5; frame++) {
                        cases.push({place: place, method: method, frame: frame});
                    }
                }
            }

            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function absoluteFrame():int {
            var frame:int = currentFrame;

            for each (var scene:Object in scenes) {
                if (scene.name == currentScene.name) {
                    break;
                }

                frame += scene.numFrames;
            }

            return frame;
        }

        private function info(label:String):void {
            trace("  " + label + ": " + currentScene.name + " " + currentFrame + " (frame " + absoluteFrame() + "), isPlaying: " + isPlaying);
        }

        private function stopAt(frame:int):void {
            tracing = false;
            gotoAndStop(SCENE_FRAMES[frame - 1], SCENE_NAMES[frame - 1]);
            tracing = true;
        }

        private function onFrame():void {
            if (!tracing) {
                return;
            }

            var frame:int = absoluteFrame();
            info("frame script " + frame);

            if (pending != null && pending.frame == frame) {
                var c:Object = pending;
                pending = null;
                runCase(c, "frame script");
            }
        }

        public function runCase(c:Object, place:String):void {
            stop();
            info(place + ": after stop()");
            this[c.method]();
            info(place + ": after " + c.method + "()");
        }

        private function onEnterFrame(e:Event):void {
            if (done) {
                return;
            }

            caseTick++;

            if (caseIndex >= 0 && caseTick < caseLength) {
                info("enterFrame " + caseTick);
                return;
            }

            caseIndex++;
            caseTick = 0;

            if (caseIndex >= cases.length) {
                tracing = false;
                done = true;
                stop();
                trace("Done");
                return;
            }

            var c:Object = cases[caseIndex];
            trace("Case " + caseIndex + ": " + c.method + "() from " + c.place + " on frame " + c.frame);

            if (c.place == "enterFrame") {
                stopAt(c.frame);
                runCase(c, "enterFrame");
                caseLength = 3;
            } else if (c.place == "frame script") {
                stopAt(c.frame == 1 ? 5 : c.frame - 1);
                play();
                pending = c;
                caseLength = 4;
            } else {
                stopAt(c.frame);
                stop();
                childCase = c;
                caseLength = 4;
            }
        }
    }
}
