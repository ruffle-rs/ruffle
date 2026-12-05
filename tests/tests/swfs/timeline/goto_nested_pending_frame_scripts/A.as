package {
    import flash.display.MovieClip;

    public class A extends MovieClip {
        public function A() {
            addFrameScript(0, frame1, 1, frame2, 2, frame3);
        }

        private function get other():MovieClip {
            return MovieClip(parent.getChildByName("other"));
        }

        private function frame1():void {
            trace(name + " frame1");
        }

        private function frame2():void {
            trace(name + " frame2 start");
            if (name == "a1") {
                // This runs inside the goto that `Main` made. `a2` and `a3` have
                // not run their scripts for this frame yet.
                other.gotoAndStop(1);
                trace("a1 is back from other.gotoAndStop(1)");
            }
            trace(name + " frame2 end");
        }

        private function frame3():void {
            trace(name + " frame3 start");
            if (name == "a2") {
                // This runs with the frame scripts of a regular frame. `a1` has
                // run its script for this frame, `a3` has not.
                other.gotoAndStop(2);
                trace("a2 is back from other.gotoAndStop(2)");
            }
            trace(name + " frame3 end");
        }
    }
}
