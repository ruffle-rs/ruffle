// Calls gotoAndPlay() with a frame label that doesn't exist on a stopped
// clip, from an enterFrame handler, and traces isPlaying before and after
// the call and on the next frame.
package {
    import flash.display.MovieClip;
    import flash.events.Event;

    public class Test extends MovieClip {
        private var ticks:int = 0;

        public function Test() {
            stop();
            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function info(label:String):void {
            trace(label + ": frame " + currentFrame + ", isPlaying: " + isPlaying);
        }

        private function onEnterFrame(e:Event):void {
            ticks++;
            info("tick " + ticks);

            if (ticks == 1) {
                try {
                    gotoAndPlay("missing");
                } catch (error:Error) {
                    trace("gotoAndPlay(\"missing\") threw " + error.errorID);
                }

                info("after gotoAndPlay(\"missing\")");
            } else if (ticks == 3) {
                removeEventListener(Event.ENTER_FRAME, onEnterFrame);
                trace("Done");
            }
        }
    }
}
