package {
    import flash.display.MovieClip;
    import flash.display.SimpleButton;
    import flash.display.Sprite;
    import flash.events.Event;

    // A clip gets something to construct after a goto elsewhere has visited it
    // and found nothing. Is it constructed in time, wherever the clip is?
    public class Main extends MovieClip {
        public var holder:Holder;
        public var quiet:MovieClip;

        private var orphan:Holder = new Holder();
        private var hidden:Holder = new Holder();
        private var frame:int = 1;

        public function Main() {
            addChild(new SimpleButton(new Sprite(), hidden, new Sprite(), new Sprite()));
            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function noOpGoto():void {
            quiet.gotoAndStop(1);
        }

        private function visit(name:String, inner:Inner):void {
            trace(name);
            noOpGoto();
            inner.gotoAndStop(2);
            trace("goto to frame 2 done");
            noOpGoto();
            inner.gotoAndStop(3);
            trace("goto to frame 3 done");
            inner.gotoAndStop(1);
        }

        private function addScriptToInner():void {
            holder.inner.addFrameScript(0, innerScript);
            noOpGoto();
            trace("goto after adding a script done");
        }

        private function innerScript():void {
            trace("added script");
        }

        private function onEnterFrame(e:Event):void {
            frame++;
            trace("enterFrame " + frame);
            switch (frame) {
                case 2:
                    visit("on the stage", holder.inner);
                    break;
                case 3:
                    visit("orphan", orphan.inner);
                    break;
                case 4:
                    visit("hidden button state", hidden.inner);
                    break;
                case 5:
                    noOpGoto();
                    orphan.inner.gotoAndStop(2);
                    holder.addChild(orphan);
                    noOpGoto();
                    orphan.inner.gotoAndStop(3);
                    trace("moved orphan done");
                    holder.removeChild(orphan);
                    break;
                case 6:
                    quiet.addFrameScript(0, addScriptToInner);
                    break;
                case 7:
                    noOpGoto();
                    // Plays through the frames, loops, and plays them again.
                    holder.inner.play();
                    break;
                case 12:
                    holder.inner.stop();
                    noOpGoto();
                    // Isn't visited until it's in the holder, and plays there.
                    var added:Inner = new Inner();
                    added.play();
                    holder.addChild(added);
                    noOpGoto();
                    break;
                case 16:
                    // The button takes its state over without removing it from the holder.
                    var state:Inner = new Inner();
                    var button:SimpleButton = new SimpleButton(state);
                    holder.addChild(state);
                    noOpGoto();
                    button.enabled = false;
                    visit("button state in a holder", state);
                    break;
                case 17:
                    removeEventListener(Event.ENTER_FRAME, onEnterFrame);
                    trace("done");
                    break;
            }
        }
    }
}
