package {
    import flash.display.MovieClip;

    public class Inner extends MovieClip {
        public function Inner() {
            stop();
            addFrameScript(2, frame3);
        }

        private function frame3():void {
            trace("frame 3 script");
        }
    }
}
