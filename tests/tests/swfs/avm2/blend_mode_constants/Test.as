package {
    import flash.display.BlendMode;
    import flash.display.Sprite;

    // Tests which constants the BlendMode class has, and their values: read
    // directly, by name, and checked with `in` and hasOwnProperty.
    public class Test extends Sprite {
        public function Test() {
            var names:Array = [
                "NORMAL", "LAYER", "MULTIPLY", "SCREEN", "LIGHTEN", "DARKEN",
                "DIFFERENCE", "ADD", "SUBTRACT", "INVERT", "ALPHA", "ERASE",
                "OVERLAY", "HARDLIGHT", "SHADER"
            ];
            for each (var name:String in names) {
                trace(name + ": " + show(BlendMode[name]) +
                    ", in: " + (name in BlendMode) +
                    ", hasOwnProperty: " + BlendMode.hasOwnProperty(name));
            }
            trace("BlendMode.SHADER: " + show(BlendMode.SHADER));
        }

        // Strings are traced quoted, so that they can be told apart from
        // undefined.
        private static function show(value:*):String {
            if (value is String) {
                return "\"" + value + "\"";
            }
            return String(value);
        }
    }
}
