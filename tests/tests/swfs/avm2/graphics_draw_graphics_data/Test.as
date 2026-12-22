package {
    import flash.display.BitmapData;
    import flash.display.GraphicsBitmapFill;
    import flash.display.GraphicsEndFill;
    import flash.display.GraphicsGradientFill;
    import flash.display.GraphicsPath;
    import flash.display.GraphicsShaderFill;
    import flash.display.GraphicsSolidFill;
    import flash.display.GraphicsStroke;
    import flash.display.GraphicsTrianglePath;
    import flash.display.IGraphicsData;
    import flash.display.MovieClip;
    import flash.display.Shape;

    // Draws a square path with drawGraphicsData after every kind of entry:
    // null, user classes implementing IGraphicsData and IGraphicsFill, and
    // the builtin classes with unusual values (special colors and alphas,
    // strokes with odd thicknesses and fills, fills and paths with missing
    // data). Each entry is drawn after each of: nothing, a solid fill and a
    // stroke. The bounds show the stroke and hitTestPoint inside
    // the square shows the fill.
    //
    // Then covers where an error stops drawing, null and empty vectors,
    // changing the path after drawing, the fill carrying over between
    // drawGraphicsData and the drawing methods, and the order in which
    // gradient arrays are coerced.
    public class Test extends MovieClip {
        private var bitmap:BitmapData = new BitmapData(4, 4, false, 0x0000FF);

        public function Test() {
            trace("// entries");
            var entries:Array = [
                "null", "CustomData", "CustomFill", "GraphicsEndFill",
                "solid", "solid 0xFFFFFFFF", "solid alpha 0", "solid alpha NaN",
                "stroke default", "stroke 0", "stroke 0.5", "stroke -1", "stroke 255", "stroke 256", "stroke 300",
                "stroke fill null", "stroke CustomFill", "stroke GraphicsEndFill", "stroke gradient",
                "stroke bitmap default",
                "gradient default", "gradient", "bitmap default", "bitmap", "shader default",
                "path default", "path commands only", "triangles default", "triangles"
            ];
            for each (var before:String in ["nothing", "solid", "stroke 4"]) {
                for each (var entry:String in entries) {
                    var list:Array = [];
                    if (before != "nothing") {
                        list.push(make(before));
                    }
                    list.push(make(entry));
                    list.push(square());
                    draw("after " + before + ": " + entry + ", square", list);
                }
            }

            trace("// errors");
            draw("solid, square, bitmap default", [make("solid"), square(), make("bitmap default")]);
            draw("solid, square, bitmap default, square", [make("solid"), square(), make("bitmap default"), square()]);
            var existing:Shape = new Shape();
            addChild(existing);
            existing.graphics.beginFill(0);
            existing.graphics.drawRect(100, 100, 10, 10);
            run("drawRect, then solid, square, bitmap default", function():void {
                existing.graphics.drawGraphicsData(Vector.<IGraphicsData>([make("solid"), square(), make("bitmap default")]));
            });
            trace("  " + describe(existing));

            trace("// vectors");
            var shape:Shape = new Shape();
            addChild(shape);
            run("null", function():void {
                shape.graphics.drawGraphicsData(null);
            });
            trace("  " + describe(shape));
            run("empty", function():void {
                shape.graphics.drawGraphicsData(new Vector.<IGraphicsData>());
            });
            trace("  " + describe(shape));
            var path:GraphicsPath = square();
            shape.graphics.drawGraphicsData(Vector.<IGraphicsData>([make("solid"), path]));
            path.data[4] = 200;
            trace("after changing the data of a drawn path: " + describe(shape));

            trace("// carrying over");
            shape = new Shape();
            addChild(shape);
            shape.graphics.drawGraphicsData(Vector.<IGraphicsData>([make("solid")]));
            shape.graphics.moveTo(10, 10);
            shape.graphics.lineTo(50, 10);
            shape.graphics.lineTo(50, 50);
            shape.graphics.lineTo(10, 50);
            shape.graphics.lineTo(10, 10);
            trace("solid, then lineTo: " + describe(shape));
            shape = new Shape();
            addChild(shape);
            shape.graphics.beginFill(0xFF0000);
            shape.graphics.drawGraphicsData(Vector.<IGraphicsData>([square()]));
            trace("beginFill, then square: " + describe(shape));

            trace("// gradient coercion");
            shape = new Shape();
            addChild(shape);
            var gradient:GraphicsGradientFill = new GraphicsGradientFill("linear",
                [noisy("color0", 0xFF0000), noisy("color1", 0x0000FF)],
                [noisy("alpha0", 1), noisy("alpha1", 1)],
                [noisy("ratio0", 0), noisy("ratio1", 255)]);
            shape.graphics.drawGraphicsData(Vector.<IGraphicsData>([gradient, square()]));
            trace("  " + describe(shape));
        }

        private function draw(label:String, list:Array):void {
            var shape:Shape = new Shape();
            addChild(shape);
            run(label, function():void {
                shape.graphics.drawGraphicsData(Vector.<IGraphicsData>(list));
            });
            trace("  " + describe(shape));
            removeChild(shape);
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

        private static function describe(shape:Shape):String {
            return "bounds=" + shape.getBounds(shape) + " hit=" + shape.hitTestPoint(30, 30, true);
        }

        private static function square():GraphicsPath {
            return new GraphicsPath(new <int>[1, 2, 2, 2, 2], new <Number>[10, 10, 50, 10, 50, 50, 10, 50, 10, 10]);
        }

        private static function noisy(name:String, value:Number):Object {
            return {
                valueOf: function():Number {
                    trace("  " + name + ".valueOf()");
                    return value;
                }
            };
        }

        private static function stroke(thickness:Number, fill:*):GraphicsStroke {
            return new GraphicsStroke(thickness, false, "normal", "none", "round", 3, fill);
        }

        private static function gradientFill():GraphicsGradientFill {
            return new GraphicsGradientFill("linear", [0xFF0000, 0x0000FF], [1, 1], [0, 255]);
        }

        private function make(name:String):IGraphicsData {
            switch (name) {
                case "null": return null;
                case "CustomData": return new CustomData();
                case "CustomFill": return new CustomFill();
                case "GraphicsEndFill": return new GraphicsEndFill();
                case "solid": return new GraphicsSolidFill(0xFF0000);
                case "solid 0xFFFFFFFF": return new GraphicsSolidFill(0xFFFFFFFF);
                case "solid alpha 0": return new GraphicsSolidFill(0xFF0000, 0);
                case "solid alpha NaN": return new GraphicsSolidFill(0xFF0000, NaN);
                case "stroke default": return new GraphicsStroke();
                case "stroke 0": return stroke(0, new GraphicsSolidFill(0));
                case "stroke 0.5": return stroke(0.5, new GraphicsSolidFill(0));
                case "stroke -1": return stroke(-1, new GraphicsSolidFill(0));
                case "stroke 4": return stroke(4, new GraphicsSolidFill(0));
                case "stroke 255": return stroke(255, new GraphicsSolidFill(0));
                case "stroke 256": return stroke(256, new GraphicsSolidFill(0));
                case "stroke 300": return stroke(300, new GraphicsSolidFill(0));
                case "stroke fill null": return stroke(6, null);
                case "stroke CustomFill": return stroke(6, new CustomFill());
                case "stroke GraphicsEndFill": return stroke(6, new GraphicsEndFill());
                case "stroke gradient": return stroke(6, gradientFill());
                case "stroke bitmap default": return stroke(6, new GraphicsBitmapFill());
                case "gradient default": return new GraphicsGradientFill();
                case "gradient": return gradientFill();
                case "bitmap default": return new GraphicsBitmapFill();
                case "bitmap": return new GraphicsBitmapFill(bitmap);
                case "shader default": return new GraphicsShaderFill();
                case "path default": return new GraphicsPath();
                case "path commands only": return new GraphicsPath(new <int>[1, 2]);
                case "triangles default": return new GraphicsTrianglePath();
                case "triangles": return new GraphicsTrianglePath(new <Number>[0, 0, 60, 0, 0, 60]);
            }
            return null;
        }
    }
}
