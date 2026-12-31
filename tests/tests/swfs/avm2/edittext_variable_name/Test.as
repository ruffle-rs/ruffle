package {
    import flash.display.MovieClip;
    import flash.events.Event;
    import flash.text.TextField;

    public class Test extends MovieClip {
        public var field:TextField;
        public var fieldVariable:String = "initial variable";

        public function Test() {
            traceState("Initial state");

            fieldVariable = "changed variable";
            traceState("Changed the variable");

            field.text = "";
            traceState("Changed the text");

            field.addEventListener(Event.CHANGE, onChange);
            stage.focus = field;
        }

        private function onChange(event:Event):void {
            traceState("Change event");

            if (field.text == "") {
                field.removeEventListener(Event.CHANGE, onChange);
                trace("Done");
            }
        }

        private function traceState(name:String):void {
            trace(name);
            trace("  text: " + field.text);
            trace("  variable: " + fieldVariable);
        }
    }
}
