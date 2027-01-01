package {
    import flash.display.*;
    import flash.events.*;
    import flash.filters.*;
    import flash.geom.*;
    import flash.media.*;
    import flash.net.*;
    import flash.system.*;
    import flash.text.*;
    import flash.text.engine.*;
    import flash.ui.*;
    import flash.utils.*;

    // Tests constructors of native classes called with the same value for every
    // argument, and without arguments when all of them are optional. Traces
    // properties of the created objects.
    public class Test extends Sprite {
        private var values:Array = [
            ["null", null], ["-1", -1], ["0.5", 0.5], ["1e10", 1e10], ["NaN", NaN], ["Infinity", Infinity], ["'a'", "a"], ["true", true]
        ];

        public function Test() {
            test(BevelFilter, 12);
            test(BlurFilter, 3);
            test(ColorMatrixFilter, 1);
            test(ConvolutionFilter, 9);
            test(DisplacementMapFilter, 9);
            test(DropShadowFilter, 11);
            test(GlowFilter, 8);
            test(GradientBevelFilter, 11);
            test(GradientGlowFilter, 11);
            test(ColorTransform, 8);
            test(Matrix, 6);
            test(Point, 2);
            test(Rectangle, 4);
            test(Vector3D, 4);
            test(SoundTransform, 2);
            test(Bitmap, 3);
            test(SimpleButton, 4);
            test(GraphicsBitmapFill, 4);
            test(GraphicsEndFill, 0);
            test(GraphicsGradientFill, 8);
            test(GraphicsPath, 3);
            test(GraphicsSolidFill, 2);
            test(GraphicsStroke, 8);
            test(GraphicsTrianglePath, 4);
            test(Event, 3, true);
            test(MouseEvent, 11, true);
            test(KeyboardEvent, 9, true);
            test(FocusEvent, 7, true);
            test(ProgressEvent, 5, true);
            test(TextEvent, 4, true);
            test(TimerEvent, 3, true);
            test(ErrorEvent, 5, true);
            test(HTTPStatusEvent, 4, true);
            test(NetStatusEvent, 4, true);
            test(StatusEvent, 5, true);
            test(ActivityEvent, 4, true);
            test(FullScreenEvent, 5, true);
            test(URLRequest, 1);
            test(URLRequestHeader, 2);
            test(URLVariables, 1);
            test(LoaderContext, 3);
            test(TextFormat, 13);
            test(TextField, 0);
            test(ElementFormat, 17);
            test(FontDescription, 6);
            test(EastAsianJustifier, 2);
            test(SpaceJustifier, 6);
            test(TabStop, 3);
            test(TextBlock, 9);
            test(TextElement, 4);
            test(GraphicElement, 6);
            test(GroupElement, 4);
            test(ContextMenuItem, 4, true);
            test(Dictionary, 1);
            test(Timer, 2, true);
            test(Namespace, 2);
            test(QName, 2);
            test(RegExp, 2);
            test(Error, 2);
        }

        private function test(cls:Class, count:int, required:Boolean = false):void {
            trace("// " + getQualifiedClassName(cls));
            // Values with the same result are grouped.
            var results:Array = [];
            var groups:Object = {};
            for each (var value:Array in values) {
                var args:Array = [];
                for (var i:int = 0; i < count; i++) {
                    args.push(value[1]);
                }
                add(results, groups, value[0], run(cls, args));
            }
            if (!required) {
                add(results, groups, "no arguments", run(cls, []));
            }
            for each (var result:String in results) {
                trace(groups[result].join(", ") + ": " + result);
            }
        }

        private function add(results:Array, groups:Object, name:String, result:String):void {
            if (!(result in groups)) {
                results.push(result);
                groups[result] = [];
            }
            groups[result].push(name);
        }

        private function run(cls:Class, args:Array):String {
            try {
                return describe(construct(cls, args));
            } catch (e:Error) {
                return Object(e).constructor + "\n  " + e.getStackTrace();
            }
        }

        private function describe(object:*):String {
            var result:Array = [];
            var type:XML = describeType(object);
            var names:Array = [];
            for each (var property:XML in type.accessor.(@access != "writeonly") + type.variable) {
                var name:String = property.@name;
                // Only properties of the class itself
                if (property.@declaredBy.length() == 0 || property.@declaredBy == type.@name) {
                    names.push(name);
                }
            }
            names.sort();
            for each (name in names) {
                try {
                    result.push(name + "=" + format(object[name]));
                } catch (e:Error) {
                    result.push(name + "=" + Object(e).constructor + "\n  " + e.getStackTrace());
                }
            }
            return result.join(" ");
        }

        private function format(value:*):String {
            if (value is Array) {
                return "[" + value + "]";
            }
            if (value is String) {
                return "'" + escape(value) + "'";
            }
            return value is Number || value is Boolean || value == null ? "" + value : getQualifiedClassName(value);
        }

        private function construct(cls:Class, a:Array):* {
            switch (a.length) {
                case 0: return new cls();
                case 1: return new cls(a[0]);
                case 2: return new cls(a[0], a[1]);
                case 3: return new cls(a[0], a[1], a[2]);
                case 4: return new cls(a[0], a[1], a[2], a[3]);
                case 5: return new cls(a[0], a[1], a[2], a[3], a[4]);
                case 6: return new cls(a[0], a[1], a[2], a[3], a[4], a[5]);
                case 7: return new cls(a[0], a[1], a[2], a[3], a[4], a[5], a[6]);
                case 8: return new cls(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]);
                case 9: return new cls(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]);
                case 11: return new cls(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], a[10]);
                case 12: return new cls(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], a[10], a[11]);
                case 13: return new cls(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], a[10], a[11], a[12]);
                case 17: return new cls(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], a[10], a[11], a[12], a[13], a[14], a[15], a[16]);
            }
            throw new Error("Unsupported number of arguments: " + a.length);
        }
    }
}
