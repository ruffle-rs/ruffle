package {
    import flash.display.Loader;
    import flash.display.MovieClip;
    import flash.display.SimpleButton;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.system.ApplicationDomain;
    import flash.system.LoaderContext;

    // Gotos on clips in different places, each after a goto on another clip that changes nothing.
    public class Main extends MovieClip {
        private static var started:Boolean = false;

        public var holder:Holder;
        public var quiet:MovieClip;
        public var movers:MovieClip;
        public var button:SimpleButton;

        private var orphan:Holder = new Holder();
        private var frame:int = 1;

        public function Main() {
            movers.stop();
            // Main is also what the last part loads.
            if (!started) {
                started = true;
                addEventListener(Event.ENTER_FRAME, onEnterFrame);
            }
        }

        private function noOpGoto():void {
            quiet.gotoAndStop(1);
        }

        private function visit(name:String, inner:Inner):void {
            trace(name);
            for each (var frame:int in [2, 3, 1]) {
                noOpGoto();
                inner.gotoAndStop(frame);
                trace("goto to frame " + frame + " done");
            }
        }

        private function onEnterFrame(e:Event):void {
            trace("enterFrame " + ++frame);
            switch (frame) {
                case 2:
                    visit("on the stage", holder.inner);
                    visit("orphan", orphan.inner);
                    visit("state of a button on the timeline", Holder(button.overState).inner);

                    var state:Inner = new Inner();
                    var stateButton:SimpleButton = new SimpleButton(state);
                    holder.addChild(state);
                    noOpGoto();
                    // The state of a button that is also a child of the holder.
                    stateButton.enabled = false;
                    visit("button state in a holder", state);
                    holder.removeChild(state);
                    break;
                case 3:
                    noOpGoto();
                    orphan.inner.gotoAndStop(2);
                    holder.addChild(orphan);
                    noOpGoto();
                    orphan.inner.gotoAndStop(3);
                    trace("moved orphan done");
                    holder.removeChild(orphan);
                    movers.gotoAndStop(2);
                    trace("goto to the mover done");
                    break;
                case 4:
                    // Goes to a frame with a script from one without, with a goto elsewhere in
                    // the middle of it.
                    holder.inner.addFrameScript(0, innerScript);
                    holder.inner.gotoAndStop(2);
                    noOpGoto();
                    holder.inner.addEventListener(Event.REMOVED, onRemoved);
                    holder.inner.gotoAndStop(1);
                    holder.inner.removeEventListener(Event.REMOVED, onRemoved);
                    trace("goto that removes a child done");
                    holder.inner.addFrameScript(0, null);
                    quiet.addFrameScript(0, addScriptToInner);
                    break;
                case 5:
                    noOpGoto();
                    // Plays through the frames, loops, and plays them again.
                    holder.inner.play();
                    break;
                case 10:
                    holder.inner.stop();
                    var context:LoaderContext = new LoaderContext(false, ApplicationDomain.currentDomain);
                    context.allowCodeImport = true;
                    var loader:Loader = new Loader();
                    loader.contentLoaderInfo.addEventListener(Event.INIT, onLoaded);
                    loader.loadBytes(loaderInfo.bytes, context);
                    var loaderHolder:Sprite = new Holder();
                    loaderHolder.addChild(loader);
                    addChild(loaderHolder);
                    removeEventListener(Event.ENTER_FRAME, onEnterFrame);
                    break;
            }
        }

        private function innerScript():void {
            trace("added script");
        }

        private function addScriptToInner():void {
            holder.inner.addFrameScript(0, innerScript);
            noOpGoto();
            trace("goto after adding a script done");
        }

        private function onRemoved(e:Event):void {
            trace("removed");
            noOpGoto();
        }

        private function onLoaded(e:Event):void {
            visit("in a loaded movie", Main(e.target.content).holder.inner);
            trace("done");
        }
    }
}
