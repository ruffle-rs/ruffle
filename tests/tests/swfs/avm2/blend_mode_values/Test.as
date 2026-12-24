package {
    import flash.display.BitmapData;
    import flash.display.BlendMode;
    import flash.display.Sprite;

    // Tests the values of the BlendMode constants, which values the blendMode
    // setter of a display object accepts and what the getter returns for
    // them, and which blendMode arguments BitmapData.draw accepts.
    //
    // Before assigning a tested value, each case first assigns "invert", so
    // that an ignored assignment can be told apart from one that sets the
    // same value.
    public class Test extends Sprite {
        private static const CONSTANTS:Array = [
            "NORMAL", "LAYER", "MULTIPLY", "SCREEN", "LIGHTEN", "DARKEN",
            "DIFFERENCE", "ADD", "SUBTRACT", "INVERT", "ALPHA", "ERASE",
            "OVERLAY", "HARDLIGHT", "SHADER"
        ];

        public function Test() {
            // Pairs of [label, value].
            var values:Array = [
                ["\"normal\"", "normal"],
                ["\"layer\"", "layer"],
                ["\"multiply\"", "multiply"],
                ["\"screen\"", "screen"],
                ["\"lighten\"", "lighten"],
                ["\"darken\"", "darken"],
                ["\"difference\"", "difference"],
                ["\"add\"", "add"],
                ["\"subtract\"", "subtract"],
                ["\"invert\"", "invert"],
                ["\"alpha\"", "alpha"],
                ["\"erase\"", "erase"],
                ["\"overlay\"", "overlay"],
                ["\"hardlight\"", "hardlight"],
                ["\"shader\"", "shader"],
                ["\"Normal\"", "Normal"],
                ["\"SHADER\"", "SHADER"],
                ["\" normal\"", " normal"],
                ["\"normal \"", "normal "],
                ["\"foo\"", "foo"],
                ["\"\"", ""],
                ["\"3\"", "3"],
                ["3", 3],
                ["15", 15],
                ["true", true],
                ["null", null],
                ["undefined", undefined],
                ["toString \"multiply\"", noisy("multiply")],
                ["toString \"shader\"", noisy("shader")],
                ["{}", {}]
            ];

            trace("// BlendMode constants");
            for each (var name:String in CONSTANTS) {
                try {
                    trace(name + ": " + show(BlendMode[name]));
                } catch (e:Error) {
                    trace(name + ": " + Object(e).constructor + " " + e.getStackTrace());
                }
            }

            var sprite:Sprite = new Sprite();
            sprite.graphics.beginFill(0xFF0000);
            sprite.graphics.drawRect(0, 0, 10, 10);
            sprite.graphics.endFill();

            trace("// initial: " + show(sprite.blendMode));

            trace("// Sprite.blendMode = value");
            for each (var pair:Array in values) {
                sprite.blendMode = "invert";
                try {
                    sprite.blendMode = pair[1];
                } catch (e:Error) {
                    trace(Object(e).constructor + " " + e.getStackTrace());
                }
                trace(pair[0] + ": " + show(sprite.blendMode));
            }

            trace("// BitmapData.draw(sprite, null, null, value)");
            var bitmapData:BitmapData = new BitmapData(10, 10, true, 0);
            for each (pair in values) {
                try {
                    bitmapData.draw(sprite, null, null, pair[1]);
                    trace(pair[0] + ": drawn");
                } catch (e:Error) {
                    trace(pair[0] + ": " + Object(e).constructor + " " + e.getStackTrace());
                }
            }
        }

        // Strings are traced quoted, so that an empty one stands out.
        private static function show(value:*):String {
            if (value is String) {
                return "\"" + value + "\"";
            }
            return String(value);
        }

        // An object that converts to the given string, and traces when it does.
        private static function noisy(result:String):Object {
            return {
                toString: function():String {
                    trace("toString called, returning \"" + result + "\"");
                    return result;
                }
            };
        }
    }
}
