package {
    import flash.display.MovieClip;

    public class Kid extends MovieClip {
        public static var count:int = 0;
        private static var ran:Array = [];

        public var id:int;

        public function Kid() {
            id = ++count;
            trace("  Kid#" + id + " ctor");
            addFrameScript(0, frame1);
        }

        private function frame1():void {
            ran.push(id);
            stop();
        }

        // Traces, in ID order, the kids whose frame script ran since the last
        // call, so that the output doesn't depend on the order of the scripts
        // in the up and over states of a button.
        public static function traceRan():void {
            if (ran.length == 0) {
                return;
            }

            ran.sort(Array.NUMERIC);
            trace("  Kid#" + ran.join(", Kid#") + ": frame 1 script");
            ran = [];
        }
    }
}
