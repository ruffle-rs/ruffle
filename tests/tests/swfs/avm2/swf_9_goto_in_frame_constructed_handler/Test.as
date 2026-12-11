package {
    import flash.display.MovieClip;
    import flash.events.Event;

    // Tests when the frame of a goto run from a frameConstructed handler is
    // constructed in SWFv9.
    //
    // "target" stays on frame 1 until the handler sends it to frame 2, which
    // places "kid", whose constructor traces, and has a frame script. The
    // handler runs in the frame in which the main timeline enters frame 2,
    // which removes "removed" and places "added" after "sibling".
    public class Test extends MovieClip {
        public var target:Target;
        public var removed:Named;
        public var sibling:Named;
        public var added:Named;

        private var enterFrames:int = 0;

        public function Test() {
            addFrameScript(1, frame2);

            addEventListener(Event.ENTER_FRAME, onEnterFrame);
            addEventListener(Event.FRAME_CONSTRUCTED, onFrameConstructed);
            addEventListener(Event.EXIT_FRAME, onExitFrame);
        }

        private function goto():void {
            target.gotoAndStop(2);
            trace("after target.gotoAndStop(2): " + target.state());
        }

        private function onEnterFrame(e:Event):void {
            trace("-- enterFrame " + enterFrames);

            enterFrames++;
        }

        private function onFrameConstructed(e:Event):void {
            trace("-- frameConstructed");

            if (enterFrames == 1) {
                goto();
            }
        }

        private function onExitFrame(e:Event):void {
            trace("-- exitFrame");

            if (enterFrames == 3) {
                removeEventListener(Event.ENTER_FRAME, onEnterFrame);
                removeEventListener(Event.FRAME_CONSTRUCTED, onFrameConstructed);
                removeEventListener(Event.EXIT_FRAME, onExitFrame);
                trace("Done");
            }
        }

        public function frame2():void {
            trace("Test frame2");
            stop();
        }
    }
}
