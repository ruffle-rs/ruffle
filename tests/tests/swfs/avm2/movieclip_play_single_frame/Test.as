package {
    import flash.display.MovieClip;

    public class Test extends MovieClip {
        public function Test() {
            super();

            trace("// Test() constructor start");
            trace("// play()");
            play();
            trace("isPlaying: " + this.isPlaying);
            trace("// stop()");
            stop();
            trace("isPlaying: " + this.isPlaying);
            addFrameScript(0, this.frame1);
            trace("// Test() constructor end");
        }

        public function frame1():void {
            trace("// Test() frame1 start");
            trace("// play()");
            play();
            trace("isPlaying: " + this.isPlaying);
            trace("// stop()");
            stop();
            trace("isPlaying: " + this.isPlaying);
            trace("// play()");
            play();
            trace("isPlaying: " + this.isPlaying);
            trace("// gotoAndPlay(1)");
            gotoAndPlay(1);
            trace("isPlaying: " + this.isPlaying);
            trace("// Test() frame1 end");
        }
    }
}
