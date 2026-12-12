package {
    import flash.display.MovieClip;
    import flash.events.Event;

    public class Main extends MovieClip {
        public var a1:A;
        public var a2:A;
        public var a3:A;
        public var other:B;

        private var frames:int = 1;

        public function Main() {
            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function onEnterFrame(e:Event):void {
            frames++;
            trace("enterFrame " + frames);
            if (frames == 2) {
                // `a1`, `a2` and `a3` are on their second frame, and none of
                // them has run its script for it yet.
                other.gotoAndStop(2);
                trace("Main is back from other.gotoAndStop(2)");
            }
            if (frames >= 5) {
                removeEventListener(Event.ENTER_FRAME, onEnterFrame);
                for (var i:int = 0; i < numChildren; i++) {
                    MovieClip(getChildAt(i)).stop();
                }
                trace("done");
            }
        }
    }
}
