package {
    import flash.display.MovieClip;

    public class Probe extends MovieClip {
        public static var report:Function;
        private var done:Boolean = false;

        public function Probe() {
            addFrameScript(2, frame3);
        }

        private function frame3():void {
            if (done || report == null) {
                return;
            }

            done = true;

            if (name == "playSameFrame") {
                stop();
                report(this, "after stop()");
                gotoAndPlay(currentFrame);
                report(this, "after gotoAndPlay(currentFrame)");
            } else if (name == "playOtherFrame") {
                stop();
                report(this, "after stop()");
                gotoAndPlay(5);
                report(this, "after gotoAndPlay(5)");
            } else if (name == "playThenStop") {
                stop();
                gotoAndPlay(currentFrame);
                report(this, "after gotoAndPlay(currentFrame)");
                stop();
                report(this, "after stop()");
            } else if (name == "playThenGotoStop") {
                stop();
                gotoAndPlay(currentFrame);
                gotoAndStop(currentFrame);
                report(this, "after gotoAndStop(currentFrame)");
            } else if (name == "stopSameFrame") {
                play();
                report(this, "after play()");
                gotoAndStop(currentFrame);
                report(this, "after gotoAndStop(currentFrame)");
            }
        }
    }
}
