package {
    import flash.display.MovieClip;
    import flash.events.Event;

    // Tests isPlaying of clips that the main timeline's frame script runs
    // gotoAndStop(5), gotoAndPlay(5), nextFrame(), prevFrame(), play() and
    // stop() on. The frame script runs on another clip than the one the
    // method is called on.
    //
    // Each of the 5-frame clips gets one method call. The main timeline's
    // frame 1 script plays all of them. Clips ending in "_P" are still
    // playing when the frame 2 script calls the method on them, clips ending
    // in "_S" are stopped with stop() right before the call.
    //
    // isPlaying and currentFrame of each clip are traced before and after
    // its call. After the frame script, isPlaying and currentFrame of all
    // clips are traced at each exitFrame and enterFrame until two frames
    // later. The frame event handlers don't trace while the frame script
    // runs.
    public dynamic class Test extends MovieClip {
        private static const METHODS:Array = ["gotoAndStop", "gotoAndPlay", "nextFrame", "prevFrame", "play", "stop"];

        private var ticks:int = 1;
        private var called:Boolean = false;
        private var inScript:Boolean = false;

        public function Test() {
            addFrameScript(0, frame1, 1, frame2);

            addEventListener(Event.ENTER_FRAME, onEnterFrame);
            addEventListener(Event.EXIT_FRAME, onExitFrame);
        }

        private function probe(method:String, suffix:String):Probe {
            return Probe(getChildByName(method + suffix));
        }

        private function callMethod(t:Probe, method:String):void {
            if (method == "gotoAndStop" || method == "gotoAndPlay") {
                t[method](5);
            } else {
                t[method]();
            }
        }

        private function traceAll(label:String):void {
            if (!called || inScript) {
                return;
            }

            trace(label);

            for each (var method:String in METHODS) {
                trace("  " + method + "_P: " + probe(method, "_P").state());
                trace("  " + method + "_S: " + probe(method, "_S").state());
            }
        }

        private function frame1():void {
            for each (var method:String in METHODS) {
                probe(method, "_P").play();
                probe(method, "_S").play();
            }
        }

        private function frame2():void {
            trace("Test frame2");
            inScript = true;

            for each (var method:String in METHODS) {
                for each (var suffix:String in ["_P", "_S"]) {
                    var t:Probe = probe(method, suffix);

                    if (suffix == "_S") {
                        t.stop();
                    }

                    var before:String = t.state();
                    callMethod(t, method);
                    trace(t.name + ": " + before + " -> " + t.state());
                }
            }

            inScript = false;
            called = true;
            stop();
        }

        private function onEnterFrame(e:Event):void {
            ticks++;
            traceAll("-- enterFrame " + ticks);
        }

        private function onExitFrame(e:Event):void {
            traceAll("-- exitFrame");

            if (ticks == 4) {
                removeEventListener(Event.ENTER_FRAME, onEnterFrame);
                removeEventListener(Event.EXIT_FRAME, onExitFrame);
                trace("Done");
            }
        }
    }
}
