// Loads a SWFv9 movie whose clips call stop() or play() and then
// gotoAndPlay() or gotoAndStop() in their own frame script, to the current
// frame or to another one, some followed by stop() or another goto. Traces
// the frame and isPlaying after some of the calls and on the following
// frames.
package {
    import flash.display.Loader;
    import flash.display.MovieClip;
    import flash.events.Event;
    import flash.net.URLRequest;

    public class Test extends MovieClip {
        private static const NAMES:Array = ["playSameFrame", "playOtherFrame", "stopSameFrame", "playThenStop", "playThenGotoStop"];

        private var loader:Loader = new Loader();
        private var ticks:int = 0;

        public function Test() {
            loader.contentLoaderInfo.addEventListener(Event.INIT, onInit);
            loader.load(new URLRequest("child.swf"));
            addChild(loader);
        }

        private function report(clip:MovieClip, label:String):void {
            trace(clip.name + " " + label + ": frame " + clip.currentFrame + ", isPlaying " + clip.isPlaying);
        }

        private function onInit(event:Event):void {
            var probe:Object = loader.contentLoaderInfo.applicationDomain.getDefinition("Probe");
            probe.report = report;
            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function onEnterFrame(event:Event):void {
            ticks++;
            trace("// Tick " + ticks);

            var child:MovieClip = MovieClip(loader.content);

            for each (var name:String in NAMES) {
                report(MovieClip(child.getChildByName(name)), "state");
            }

            if (ticks == 5) {
                removeEventListener(Event.ENTER_FRAME, onEnterFrame);
                trace("Done");
            }
        }
    }
}
