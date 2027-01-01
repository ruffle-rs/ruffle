package {
    import flash.display.MovieClip;
    import flash.events.Event;

    public dynamic class Test extends MovieClip {
        private var ticks:int = 0;

        public function Test() {
            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function state(name:String, label:String):void {
            var clip:MovieClip = MovieClip(getChildByName(name));
            trace(name + " " + label + ": frame " + clip.currentFrame + ", isPlaying " + clip.isPlaying);
        }

        private function callGotoAndPlay(name:String, frame:Object):void {
            var clip:MovieClip = MovieClip(getChildByName(name));
            clip.stop();
            state(name, "after stop()");

            try {
                clip.gotoAndPlay(frame);
            } catch (e:Error) {
                trace(Object(e).constructor);
                trace(e.getStackTrace());
            }

            state(name, "after gotoAndPlay()");
        }

        private function onEnterFrame(event:Event):void {
            ticks++;
            trace("// Tick " + ticks);

            if (ticks == 1) {
                callGotoAndPlay("throwingToString", {
                    toString: function():String {
                        throw new Error("toString");
                    }
                });
                callGotoAndPlay("throwingValueOf", {
                    valueOf: function():* {
                        throw new Error("valueOf");
                    },
                    toString: null
                });
                callGotoAndPlay("workingToString", {
                    toString: function():String {
                        return "3";
                    }
                });
            }

            state("throwingToString", "state");
            state("throwingValueOf", "state");
            state("workingToString", "state");

            if (ticks == 3) {
                removeEventListener(Event.ENTER_FRAME, onEnterFrame);
                trace("Done");
            }
        }
    }
}
