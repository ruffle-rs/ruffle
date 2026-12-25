package {
    import flash.display.MovieClip;

    // Is placed by the timeline, and moves itself while it's being constructed.
    public class Mover extends MovieClip {
        public function Mover() {
            var quiet:MovieClip = MovieClip(root).quiet;
            quiet.gotoAndStop(1);
            root.stage.addChild(this);
            quiet.gotoAndStop(1);
            trace("Mover constructed");
        }
    }
}
