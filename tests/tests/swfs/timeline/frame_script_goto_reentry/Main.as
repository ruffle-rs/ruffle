package {
    import flash.display.MovieClip;
    import flash.events.Event;

    public dynamic class Main extends MovieClip {
        public function Main() {
            var b:MovieClip = MovieClip(getChildByName("indicator"));
            b.stop();
            install(MovieClip(getChildByName("control")), b, false, "control");
            install(MovieClip(getChildByName("subject")), b, true, "subject");
            var reverse:MovieClip = MovieClip(getChildByName("reverse"));
            var reverseIndicator:MovieClip = MovieClip(getChildByName("reverseIndicator"));
            reverseIndicator.stop();
            reverseIndicator.addFrameScript(1, function():void {
                trace("reverse B frame script: " + reverseIndicator.currentFrame);
                reverse.gotoAndPlay("OUTRO");
                trace("reverse after goto A: " + reverse.currentFrame);
            });
            install(reverse, reverseIndicator, true, "reverse");
            addFrameScript(1, function():void { MovieClip(getChildByName("control")).play(); },
                7, function():void { MovieClip(getChildByName("subject")).play(); },
                13, function():void { reverse.play(); },
                21, function():void { trace("DONE"); stop(); });
        }

        private function install(a:MovieClip, b:MovieClip, jumpB:Boolean, tag:String):void {
            a.stop();
            a.addEventListener("ARRIVED", function(e:Event):void {
                if (tag != "reverse") {
                    a.gotoAndPlay("OUTRO");
                    trace(tag + " after goto A: " + a.currentFrame);
                }
                if (jumpB) {
                    b.gotoAndStop(2);
                    trace(tag + " after goto B: " + a.currentFrame);
                }
            });
            a.addFrameScript(1, function():void {
                trace(tag + " ARRIVED: " + a.currentFrame);
                a.dispatchEvent(new Event("ARRIVED"));
                trace(tag + " stop: " + a.currentFrame);
                a.stop();
            }, 2, function():void { trace(tag + " UNEXPECTED skipped frame: " + a.currentFrame); },
               4, function():void { trace(tag + " finished: " + a.currentFrame); a.stop(); });
        }

    }
}
