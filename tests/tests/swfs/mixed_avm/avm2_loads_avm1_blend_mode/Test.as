package {
    import flash.display.Loader;
    import flash.display.MovieClip;
    import flash.events.Event;
    import flash.net.URLRequest;

    // Loads an AVM1 SWF (avm1_child.swf) that reads blendMode of its root and
    // sets it to 15 in its first frame. On INIT, this movie reads blendMode of
    // the loaded AVM1Movie and sets it to "multiply".
    //
    // Then both movies exchange blendMode values (see avm1_child.as for how
    // they take turns): first the AVM1 movie sets values and this movie reads
    // them, then this movie sets the values below and the AVM1 movie reads
    // them. Before each value, blendMode is set to "invert", so that a value
    // which doesn't change it can be told apart from one that does.
    public class Test extends MovieClip {
        private static const VALUES:Array = [
            "normal", "layer", "multiply", "screen", "lighten", "darken",
            "difference", "add", "subtract", "invert", "alpha", "erase",
            "overlay", "hardlight", "shader", "Normal", "foo", "", "15", 3,
            null, undefined
        ];

        private var loader:Loader = new Loader();
        private var avm2Turn:Boolean = false;
        private var index:int = 0;

        public function Test() {
            loader.contentLoaderInfo.addEventListener(Event.INIT, onInit);
            addChild(loader);
            loader.load(new URLRequest("avm1_child.swf"));
        }

        private static function describe(value:*):String {
            if (value is String) {
                return "\"" + value + "\"";
            }
            return String(value);
        }

        private function onInit(event:Event):void {
            trace("avm2: init: content: " + loader.content);
            trace("avm2: init: blendMode: " + describe(loader.content.blendMode));
            loader.content.blendMode = "multiply";
            trace("avm2: init: after blendMode = \"multiply\": " + describe(loader.content.blendMode));
            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function onEnterFrame(event:Event):void {
            var content:* = loader.content;
            if (!avm2Turn) {
                if (content.x != -1) {
                    if (content.x != content.y) {
                        trace("avm2: blendMode: " + describe(content.blendMode));
                        content.y = content.x;
                    }
                    return;
                }
                avm2Turn = true;
            } else if (content.x != content.y) {
                return;
            }

            if (index == VALUES.length) {
                content.y = -1;
                removeEventListener(Event.ENTER_FRAME, onEnterFrame);
                return;
            }

            var value:* = VALUES[index];
            content.blendMode = "invert";
            try {
                content.blendMode = value;
            } catch (e:Error) {
                trace("avm2: " + Object(e).constructor + " " + e.getStackTrace());
            }
            trace("avm2: blendMode = " + describe(value) + ": " + describe(content.blendMode));
            index++;
            content.y = 100 + index;
        }
    }
}
