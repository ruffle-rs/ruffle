package {
    import flash.display.BitmapData;
    import flash.display.GraphicsBitmapFill;
    import flash.display.GraphicsGradientFill;
    import flash.display.GraphicsPath;
    import flash.display.GraphicsShaderFill;
    import flash.display.GraphicsSolidFill;
    import flash.display.GraphicsStroke;
    import flash.display.GraphicsTrianglePath;
    import flash.display.Loader;
    import flash.display.MovieClip;
    import flash.display.Shader;
    import flash.geom.Matrix;
    import flash.net.URLRequest;

    // Covers the IGraphicsData classes without drawing them: the defaults of
    // all properties, every string property that takes enumerated values set
    // through the setter and through the constructor to every documented
    // value, case variants, whitespace, an empty string, an invalid value,
    // null and undefined, whether objects passed to the constructors are
    // kept by reference, and every combination of a GraphicsPath drawing
    // method and a state of the commands and data vectors. A child SWF of a
    // lower version calls cubicCurveTo.
    public class Test extends MovieClip {
        public function Test() {
            trace("// defaults");
            dump("GraphicsStroke", new GraphicsStroke(),
                ["thickness", "pixelHinting", "scaleMode", "caps", "joints", "miterLimit", "fill"]);
            dump("GraphicsGradientFill", new GraphicsGradientFill(),
                ["type", "colors", "alphas", "ratios", "matrix", "spreadMethod", "interpolationMethod", "focalPointRatio"]);
            dump("GraphicsPath", new GraphicsPath(), ["commands", "data", "winding"]);
            dump("GraphicsTrianglePath", new GraphicsTrianglePath(), ["vertices", "indices", "uvtData", "culling"]);
            dump("GraphicsSolidFill", new GraphicsSolidFill(), ["color", "alpha"]);
            dump("GraphicsBitmapFill", new GraphicsBitmapFill(), ["bitmapData", "matrix", "repeat", "smooth"]);
            dump("GraphicsShaderFill", new GraphicsShaderFill(), ["shader", "matrix"]);

            trace("// enumerated values");
            // [class name, property, accepted values]
            var properties:Array = [
                ["GraphicsStroke", "scaleMode", ["none", "horizontal", "vertical", "normal"]],
                ["GraphicsStroke", "caps", ["none", "square", "round"]],
                ["GraphicsStroke", "joints", ["miter", "bevel", "round"]],
                ["GraphicsGradientFill", "type", ["linear", "radial"]],
                ["GraphicsGradientFill", "spreadMethod", ["pad", "reflect", "repeat"]],
                ["GraphicsGradientFill", "interpolationMethod", ["rgb", "linearRGB"]],
                ["GraphicsPath", "winding", ["evenOdd", "nonZero"]],
                ["GraphicsTrianglePath", "culling", ["none", "positive", "negative"]]
            ];
            for each (var property:Array in properties) {
                var first:String = property[2][0];
                var values:Array = property[2].concat([
                    first.toUpperCase(),
                    first.charAt(0).toUpperCase() + first.substr(1),
                    " " + first,
                    "",
                    "invalid",
                    null,
                    undefined
                ]);
                for each (var how:String in ["setter", "constructor"]) {
                    for each (var value:* in values) {
                        setEnum(property[0], property[1], how, value);
                    }
                }
            }

            trace("// references");
            var commands:Vector.<int> = new Vector.<int>();
            var data:Vector.<Number> = new Vector.<Number>();
            var path:GraphicsPath = new GraphicsPath(commands, data);
            trace("GraphicsPath: commands " + (path.commands === commands) + ", data " + (path.data === data));
            var vertices:Vector.<Number> = new Vector.<Number>();
            var indices:Vector.<int> = new Vector.<int>();
            var uvtData:Vector.<Number> = new Vector.<Number>();
            var triangles:GraphicsTrianglePath = new GraphicsTrianglePath(vertices, indices, uvtData);
            trace("GraphicsTrianglePath: vertices " + (triangles.vertices === vertices) + ", indices " +
                (triangles.indices === indices) + ", uvtData " + (triangles.uvtData === uvtData));
            var colors:Array = [0xFF0000, 0x0000FF];
            var alphas:Array = [1, 1];
            var ratios:Array = [0, 255];
            var matrix:Matrix = new Matrix();
            var gradient:GraphicsGradientFill = new GraphicsGradientFill("linear", colors, alphas, ratios, matrix);
            trace("GraphicsGradientFill: colors " + (gradient.colors === colors) + ", alphas " +
                (gradient.alphas === alphas) + ", ratios " + (gradient.ratios === ratios) + ", matrix " +
                (gradient.matrix === matrix));
            var bitmapData:BitmapData = new BitmapData(1, 1);
            var bitmapFill:GraphicsBitmapFill = new GraphicsBitmapFill(bitmapData, matrix);
            trace("GraphicsBitmapFill: bitmapData " + (bitmapFill.bitmapData === bitmapData) + ", matrix " +
                (bitmapFill.matrix === matrix));
            var shader:Shader = new Shader();
            var shaderFill:GraphicsShaderFill = new GraphicsShaderFill(shader, matrix);
            trace("GraphicsShaderFill: shader " + (shaderFill.shader === shader) + ", matrix " +
                (shaderFill.matrix === matrix));
            var solidFill:GraphicsSolidFill = new GraphicsSolidFill();
            var stroke:GraphicsStroke = new GraphicsStroke(1, false, "normal", "none", "round", 3, solidFill);
            trace("GraphicsStroke: fill " + (stroke.fill === solidFill));
            run("GraphicsGradientFill with a Number as matrix", function():void {
                var objectMatrix:GraphicsGradientFill = new GraphicsGradientFill("linear", null, null, null, 5);
                trace("  matrix=" + objectMatrix.matrix);
            });

            trace("// GraphicsPath methods");
            var methods:Array = [
                ["moveTo", [1, 2]],
                ["lineTo", [1, 2]],
                ["curveTo", [1, 2, 3, 4]],
                ["cubicCurveTo", [1, 2, 3, 4, 5, 6]],
                ["wideMoveTo", [1, 2]],
                ["wideLineTo", [1, 2]]
            ];
            var states:Array = ["no vectors", "commands only", "data only", "fixed commands", "fixed data"];
            for each (var method:Array in methods) {
                for each (var state:String in states) {
                    callPathMethod(method[0], method[1], state);
                }
            }
            path.lineTo(7, 8);
            trace("vectors passed to the constructor after lineTo: commands=" + commands + " data=" + data);

            var loader:Loader = new Loader();
            loader.load(new URLRequest("child.swf"));
        }

        private static function setEnum(className:String, property:String, how:String, value:*):void {
            run(className + "." + property + " = " + describe(value) + " through the " + how, function():void {
                var object:Object;
                if (how == "setter") {
                    object = construct(className, property, undefined, false);
                    object[property] = value;
                } else {
                    object = construct(className, property, value, true);
                }
                trace("  " + property + "=" + describe(object[property]));
            });
        }

        // Constructs an object, passing the value of the given property to
        // the constructor if pass is true.
        private static function construct(className:String, property:String, value:*, pass:Boolean):Object {
            switch (className) {
                case "GraphicsStroke":
                    if (!pass) return new GraphicsStroke();
                    if (property == "scaleMode") return new GraphicsStroke(NaN, false, value);
                    if (property == "caps") return new GraphicsStroke(NaN, false, "normal", value);
                    return new GraphicsStroke(NaN, false, "normal", "none", value);
                case "GraphicsGradientFill":
                    if (!pass) return new GraphicsGradientFill();
                    if (property == "type") return new GraphicsGradientFill(value);
                    if (property == "spreadMethod") return new GraphicsGradientFill("linear", null, null, null, null, value);
                    return new GraphicsGradientFill("linear", null, null, null, null, "pad", value);
                case "GraphicsPath":
                    if (!pass) return new GraphicsPath();
                    return new GraphicsPath(null, null, value);
                case "GraphicsTrianglePath":
                    if (!pass) return new GraphicsTrianglePath();
                    return new GraphicsTrianglePath(null, null, null, value);
            }
            return null;
        }

        private static function callPathMethod(method:String, args:Array, state:String):void {
            var path:GraphicsPath;
            switch (state) {
                case "no vectors": path = new GraphicsPath(); break;
                case "commands only": path = new GraphicsPath(new <int>[1]); break;
                case "data only": path = new GraphicsPath(null, new <Number>[9, 9]); break;
                case "fixed commands": path = new GraphicsPath(new Vector.<int>(1, true), new <Number>[9, 9]); break;
                case "fixed data": path = new GraphicsPath(new <int>[1], new Vector.<Number>(2, true)); break;
            }
            run(method + "(" + args + ") with " + state, function():void {
                path[method].apply(path, args);
            });
            trace("  commands=" + path.commands + " data=" + path.data);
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

        private static function dump(name:String, object:Object, properties:Array):void {
            var parts:Array = [];
            for each (var property:String in properties) {
                parts.push(property + "=" + describe(object[property]));
            }
            trace(name + ": " + parts.join(" "));
        }

        private static function describe(value:*):String {
            return value is String ? "\"" + value + "\"" : String(value);
        }
    }
}
