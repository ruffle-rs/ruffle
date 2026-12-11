package {
    import flash.display.MovieClip;

    // A looping 2-frame clip whose frame scripts run the case the main
    // timeline hands to it.
    public class Child extends MovieClip {
        public function Child() {
            addFrameScript(0, onFrame, 1, onFrame);
        }

        private function onFrame():void {
            var main:Test = Test(parent);
            var c:Object = main.childCase;

            if (c != null) {
                main.childCase = null;
                main.runCase(c, "child frame script");
            }
        }
    }
}
