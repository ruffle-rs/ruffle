package {
    import flash.display.MovieClip;

    public class Kid extends MovieClip {
        public function Kid() {
            trace("Kid constructed in frame " + MovieClip(parent).currentFrame);
        }
    }
}
