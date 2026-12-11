package {
    import flash.display.MovieClip;

    public class Jumper extends MovieClip {
        public function Jumper() {
            addFrameScript(0, frame1, 2, frame3);
        }

        private function frame1():void {
            trace(name + " frame1, going to frame 3");
            // A frame script can't go to a frame while it runs: this is queued.
            gotoAndStop(3);
            trace(name + " frame1 end");
        }

        private function frame3():void {
            trace(name + " frame3");
        }
    }
}
