package {
    import flash.display.MovieClip;

    public class Scripted extends MovieClip {
        public function Scripted() {
            addFrameScript(0, frame1, 1, frame2);
        }

        private function frame1():void {
            trace(name + " frame1");
        }

        private function frame2():void {
            trace(name + " frame2");
            stop();
        }
    }
}
