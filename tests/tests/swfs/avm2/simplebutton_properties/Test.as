package {
    import flash.display.MovieClip;
    import flash.display.SimpleButton;
    import flash.events.Event;

    // Button symbols are defined with DefineButton, and with DefineButton2
    // with and without its TrackAsMenu flag. Instances come from the timeline,
    // from linked classes and from the SimpleButton constructor. Every
    // property is toggled on its own, with all of them traced after each
    // change. Then the timeline removes and places again one changed button,
    // and moves another.
    public class Test extends MovieClip {
        public var timelinePush:SimpleButton;
        public var timelineMenu:SimpleButton;
        public var timelineOld:SimpleButton;

        private var originals:Object = {};

        public function Test() {
            trace("// linked class instances");
            TracingButton.traceConstructor = true;
            new PushButton();
            new MenuButton();
            new OldButton();

            trace("// changed before super()");
            TracingButton.setBeforeSuper = true;
            new PushButton();
            new MenuButton();
            TracingButton.setBeforeSuper = false;
            TracingButton.traceConstructor = false;

            trace("// timeline instances");
            dump("timelinePush", timelinePush);
            dump("timelineMenu", timelineMenu);
            dump("timelineOld", timelineOld);

            trace("// constructor");
            dump("new SimpleButton()", new SimpleButton());

            trace("// toggling");
            toggleAll("new SimpleButton()", new SimpleButton());
            toggleAll("timelineMenu", timelineMenu);

            trace("// a changed instance vs a new instance of the same symbol");
            var menu:MenuButton = new MenuButton();
            menu.trackAsMenu = false;
            menu.enabled = false;
            menu.useHandCursor = false;
            dump("changed MenuButton", menu);
            dump("new MenuButton()", new MenuButton());
            dump("timelineMenu", timelineMenu);

            trace("// after adding to and removing from the display list");
            var push:PushButton = new PushButton();
            push.trackAsMenu = true;
            push.enabled = false;
            push.useHandCursor = false;
            addChild(push);
            removeChild(push);
            dump("changed PushButton", push);

            trace("// changing timeline instances");
            for each (var name:String in ["timelinePush", "timelineMenu"]) {
                var button:SimpleButton = getChildByName(name) as SimpleButton;
                button.trackAsMenu = !button.trackAsMenu;
                button.enabled = false;
                button.useHandCursor = false;
                originals[name] = button;
                dump(name, button);
            }
            TracingButton.traceConstructor = true;
            addEventListener(Event.EXIT_FRAME, onExitFrame);
        }

        private function onExitFrame(event:Event):void {
            trace("// exitFrame " + currentFrame);
            for each (var name:String in ["timelinePush", "timelineMenu"]) {
                var button:SimpleButton = getChildByName(name) as SimpleButton;
                if (button == null) {
                    trace(name + ": absent");
                } else {
                    var instance:String = button == originals[name] ? "same" : "new";
                    dump(name + " (" + instance + " instance)", button);
                }
            }
            if (currentFrame == 3) {
                stop();
                removeEventListener(Event.EXIT_FRAME, onExitFrame);
            }
        }

        private function toggleAll(name:String, button:SimpleButton):void {
            for each (var property:String in ["enabled", "useHandCursor", "trackAsMenu"]) {
                var original:Boolean = button[property];
                button[property] = !original;
                dump(name + "." + property + " = " + !original, button);
                button[property] = original;
                dump(name + "." + property + " = " + original, button);
            }
        }

        private function dump(name:String, button:SimpleButton):void {
            trace(name + ": " + describe(button));
        }

        public static function describe(button:SimpleButton):String {
            if (button == null) {
                return "null";
            }
            return "enabled=" + button.enabled +
                " useHandCursor=" + button.useHandCursor +
                " trackAsMenu=" + button.trackAsMenu;
        }
    }
}
