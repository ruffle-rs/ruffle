package {
    import flash.display.GraphicsGradientFill;
    import flash.display.GraphicsPath;
    import flash.display.GraphicsStroke;
    import flash.display.GraphicsTrianglePath;
    import flash.display.Sprite;

    // Tests how IGraphicsData classes validate properties with enumerated
    // values: which argument is reported when several arguments of the
    // constructor are invalid, when and how many times objects are converted
    // to strings, and which value a property has after an invalid one was set.
    public class Test extends Sprite {
        public function Test() {
            testInvalidArguments();
            testConversions();
            testInvalidSetters();
            trace("// Done");
        }

        // Every combination of valid and invalid arguments.
        private static function testInvalidArguments():void {
            for (var i:int = 0; i < 8; i++) {
                var a:Boolean = (i & 1) != 0;
                var b:Boolean = (i & 2) != 0;
                var c:Boolean = (i & 4) != 0;
                run("GraphicsStroke, invalid: scaleMode " + a + ", caps " + b + ", joints " + c, function():void {
                    var stroke:GraphicsStroke = new GraphicsStroke(1, true, a ? "x" : "vertical", b ? "y" : "square", c ? "z" : "bevel");
                    trace("  " + [stroke.scaleMode, stroke.caps, stroke.joints]);
                });
                run("GraphicsGradientFill, invalid: type " + a + ", spreadMethod " + b + ", interpolationMethod " + c, function():void {
                    var fill:GraphicsGradientFill = new GraphicsGradientFill(a ? "x" : "radial", null, null, null, null, b ? "y" : "reflect", c ? "z" : "linearRGB");
                    trace("  " + [fill.type, fill.spreadMethod, fill.interpolationMethod]);
                });
            }
        }

        private static function testConversions():void {
            for each (var invalid:String in ["", "type", "spreadMethod", "interpolationMethod"]) {
                run("GraphicsGradientFill, noisy arguments, invalid: " + invalid, function():void {
                    var fill:GraphicsGradientFill = new GraphicsGradientFill(
                        noisy("type", invalid == "type" ? "x" : "radial"), null, null, null, null,
                        noisy("spreadMethod", invalid == "spreadMethod" ? "x" : "repeat"),
                        noisy("interpolationMethod", invalid == "interpolationMethod" ? "x" : "linearRGB"));
                    trace("  " + [fill.type, fill.spreadMethod, fill.interpolationMethod]);
                    trace("  typeof spreadMethod: " + typeof fill.spreadMethod);
                });
            }
            for each (invalid in ["", "scaleMode", "caps", "joints"]) {
                run("GraphicsStroke, noisy arguments, invalid: " + invalid, function():void {
                    var stroke:GraphicsStroke = new GraphicsStroke(1, true,
                        noisy("scaleMode", invalid == "scaleMode" ? "x" : "vertical"),
                        noisy("caps", invalid == "caps" ? "x" : "square"),
                        noisy("joints", invalid == "joints" ? "x" : "bevel"));
                    trace("  " + [stroke.scaleMode, stroke.caps, stroke.joints]);
                });
            }
            // The matrix is a number, combined with other invalid arguments.
            for each (invalid in ["", "type", "spreadMethod"]) {
                run("GraphicsGradientFill, noisy arguments, invalid: matrix " + invalid, function():void {
                    var fill:GraphicsGradientFill = new GraphicsGradientFill(
                        noisy("type", invalid == "type" ? "x" : "radial"), null, null, null, 5,
                        noisy("spreadMethod", invalid == "spreadMethod" ? "x" : "repeat"));
                    trace("  " + [fill.type, fill.spreadMethod, fill.matrix]);
                });
            }
            for each (var value:* in [5, true, ["pad"], ["x"], undefined, null]) {
                run("GraphicsGradientFill, spreadMethod " + (value is Array ? "array " : "") + value, function():void {
                    var fill:GraphicsGradientFill = new GraphicsGradientFill("radial", null, null, null, null, value);
                    trace("  " + fill.spreadMethod);
                });
            }
        }

        private static function testInvalidSetters():void {
            var cases:Array = [
                [new GraphicsStroke(1, true, "vertical", "square", "bevel"), ["scaleMode", "caps", "joints"]],
                [new GraphicsGradientFill("radial", null, null, null, null, "reflect", "linearRGB"), ["type", "spreadMethod", "interpolationMethod"]],
                [new GraphicsPath(null, null, "nonZero"), ["winding"]],
                [new GraphicsTrianglePath(null, null, null, "positive"), ["culling"]]
            ];
            for each (var pair:Array in cases) {
                for each (var property:String in pair[1]) {
                    var object:Object = pair[0];
                    run("setter of " + property, function():void {
                        object[property] = noisy(property, "x");
                    });
                    trace("  value afterwards: " + object[property]);
                }
            }
        }

        // Returns an object that traces when it's converted to a primitive.
        private static function noisy(name:String, value:String):* {
            return {
                toString: function():String {
                    trace("  " + name + ".toString()");
                    return value;
                },
                valueOf: function():String {
                    trace("  " + name + ".valueOf()");
                    return value;
                }
            };
        }

        private static function run(label:String, f:Function):void {
            trace(label);
            try {
                f();
            } catch (e:Error) {
                trace("  " + Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
        }
    }
}
