package {
    import flash.display.MovieClip;

    // Compile with the AIR SDK (this one was built with 51.3.4):
    //   mxmlc -omit-trace-statements=false -output test.swf Test.as
    // Its compiler writes ABC 47.16, which has a `float` constant pool between
    // the doubles and the strings. output.air.txt is what AIR 51.3.4 (adl,
    // macOS arm64) traces. output.flash.txt has the errors that Flash Player
    // 32.0.0.465 (debugger, macOS) logs: it rejects the file.
    public class Test extends MovieClip {
        public function Test() {
            trace("// constants from the pools before and after the float pool");
            trace(123456789);
            trace(4000000000);
            trace(0.1);
            trace("a string");
        }

        // Never called: `float` is not implemented. Its literals are what puts
        // values in the float pool.
        private function unused():void {
            var a:float = 1.5f;
            var b:float = 0.1f;
            trace(a, b);
        }
    }
}
