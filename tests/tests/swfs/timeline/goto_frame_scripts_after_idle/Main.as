package {
    import flash.display.MovieClip;
    import flash.events.Event;

    public class Main extends MovieClip {
        public var holder:Holder;
        public var quiet:Quiet;

        private var frames:int = 1;

        public function Main() {
            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        // Runs a goto that doesn't change anything: `quiet` is on its first frame already.
        private function noOpGoto():void {
            quiet.gotoAndStop(1);
        }

        private function addScripted(to:MovieClip, childName:String):void {
            var child:Scripted = new Scripted();
            child.name = childName;
            to.addChild(child);
        }

        private function quietScript():void {
            trace("quiet script");
        }

        private function onEnterFrame(e:Event):void {
            frames++;
            trace("enterFrame " + frames);
            switch (frames) {
                case 2:
                    // No clip has a frame script to run.
                    noOpGoto();
                    trace("goto 2 done");
                    break;
                case 3:
                    // A clip with a frame script is added to an object that has been walked.
                    addScripted(holder, "late");
                    noOpGoto();
                    trace("goto 3 done");
                    break;
                case 4:
                    // The same, under a container that is added just before.
                    var inner:Holder = new Holder();
                    inner.name = "inner";
                    holder.addChild(inner);
                    addScripted(inner, "deep");
                    noOpGoto();
                    trace("goto 4 done");
                    break;
                case 5:
                    // A clip that has none gets a frame script.
                    quiet.addFrameScript(0, quietScript);
                    noOpGoto();
                    trace("goto 5 done");
                    break;
                case 6:
                    // A frame script that goes to another frame.
                    var jumper:Jumper = new Jumper();
                    jumper.name = "jumper";
                    holder.addChild(jumper);
                    noOpGoto();
                    trace("goto 6 done");
                    break;
                case 7:
                    removeEventListener(Event.ENTER_FRAME, onEnterFrame);
                    noOpGoto();
                    trace("done");
                    break;
            }
        }
    }
}
