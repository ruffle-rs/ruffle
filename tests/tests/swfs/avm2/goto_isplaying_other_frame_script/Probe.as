package {
    import flash.display.MovieClip;

    public class Probe extends MovieClip {
        public function state():String {
            return "currentFrame = " + currentFrame + ", isPlaying = " + isPlaying;
        }
    }
}
