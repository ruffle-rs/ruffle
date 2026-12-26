package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.utils.setTimeout;

    // Where Event.RENDER lands in a frame. A timeout that is due by the end of
    // the frame shows whether it is part of the frame or comes later.
    public class Test extends Sprite {
        private var frame:int = -20;

        public function Test() {
            stage.addEventListener(Event.ENTER_FRAME, onEvent);
            stage.addEventListener(Event.FRAME_CONSTRUCTED, onEvent);
            stage.addEventListener(Event.EXIT_FRAME, onEvent);
            stage.addEventListener(Event.RENDER, onEvent);
        }

        private function onEvent(e:Event):void {
            if (e.type == Event.ENTER_FRAME) {
                frame++;
            }
            // Skips the frames in which the player is still starting up.
            if (frame < 1 || frame > 5) {
                return;
            }
            if (frame == 5) {
                frame++;
                trace("done");
                return;
            }
            trace(frame + ": " + e.type);

            if (e.type == Event.ENTER_FRAME) {
                setTimeout(onTimeout, 15);
            }
            if (frame == 1 && e.type == Event.ENTER_FRAME
                || frame == 2 && e.type == Event.EXIT_FRAME
                || frame == 3 && e.type != Event.EXIT_FRAME) {
                trace("   invalidate");
                stage.invalidate();
            }
        }

        private function onTimeout():void {
            trace("   timeout");
        }
    }
}
