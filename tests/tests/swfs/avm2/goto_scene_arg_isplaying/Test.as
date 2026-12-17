package {
    import flash.display.MovieClip;
    import flash.events.Event;

    // Tests currentScene, currentFrame and isPlaying of a main timeline with
    // three scenes, A (frames 1-2), B (frame 3) and C (frames 4-5), around
    // gotoAndPlay() and gotoAndStop() calls with a scene argument.
    //
    // Each case starts on frame 4 (frame 1 of scene C), calls stop() or play()
    // and then gotoAndPlay() or gotoAndStop() to frame 2 of scene A, frame 1
    // of scene B or frame 1 of scene C (the current frame). The calls are made
    // in an enterFrame handler and in the main timeline's own frame script
    // for frame 4 (reached by playing into it).
    //
    // The state is traced after stop() or play(), after the goto, in each
    // main timeline frame script and at each enterFrame until the case ends.
    // Frame scripts that run while a case is being set up are not traced.
    public class Test extends MovieClip {
        private static const SCENE_NAMES:Array = ["A", "A", "B", "C", "C"];
        private static const SCENE_FRAMES:Array = [1, 2, 1, 1, 2];

        private var cases:Array = [];
        private var caseIndex:int = -1;
        private var caseTick:int = 0;
        private var caseLength:int = 0;
        private var pending:Object = null;
        private var tracing:Boolean = false;
        private var done:Boolean = false;

        public function Test() {
            addFrameScript(0, onFrame, 1, onFrame, 2, onFrame, 3, onFrame, 4, onFrame);

            var targets:Array = [
                ["gotoAndPlay", 2, "A"],
                ["gotoAndPlay", 1, "B"],
                ["gotoAndPlay", 1, "C"],
                ["gotoAndStop", 2, "A"],
                ["gotoAndStop", 1, "B"],
                ["gotoAndStop", 1, "C"]
            ];

            for each (var place:String in ["enterFrame", "frame script"]) {
                for each (var target:Array in targets) {
                    for each (var before:String in ["stop", "play"]) {
                        cases.push({place: place, before: before, method: target[0], frame: target[1], scene: target[2]});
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

            if (pending != null && frame == 4) {
                var c:Object = pending;
                pending = null;
                runCase(c, "frame script");
            }
        }

        private function runCase(c:Object, place:String):void {
            this[c.before]();
            info(place + ": after " + c.before + "()");
            this[c.method](c.frame, c.scene);
            info(place + ": after " + c.method + "(" + c.frame + ", \"" + c.scene + "\")");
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
            trace("Case " + caseIndex + ": " + c.before + "(), then " + c.method + "(" + c.frame + ", \"" + c.scene + "\") from " + c.place);

            if (c.place == "enterFrame") {
                stopAt(4);
                runCase(c, "enterFrame");
                caseLength = 3;
            } else {
                stopAt(3);
                play();
                pending = c;
                caseLength = 4;
            }
        }
    }
}
