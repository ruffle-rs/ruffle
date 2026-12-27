package {
    import flash.display.Sprite;
    import flash.text.TextField;

    // Tests which values some enum-like and numeric properties of TextField
    // accept (type, antiAliasType, gridFitType, sharpness, thickness, maxChars
    // and colors), and what the getters return for them.
    //
    // Before assigning a tested value, each case first assigns a different
    // one, so that an ignored assignment can be told apart from one that sets
    // the same value. Enum-like properties are tested with each of their
    // values as the previous one.
    public class Test extends Sprite {
        private static const NUMBERS:Array = [
            0, 1, -1, 0.1, 1.9, -1.9, 199.9, 200, 201, -200, -201, 399.9, 400,
            401, -400, -401, 1000000, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF,
            0x1234567890, -0x80000000, NaN, Infinity, -Infinity, null,
            undefined, true, "12", "0x10", "foo", ""
        ];

        public function Test() {
            trace("// defaults");
            var field:TextField = new TextField();
            for each (var property:String in [
                "type", "antiAliasType", "gridFitType", "textInteractionMode",
                "sharpness", "thickness", "maxChars", "backgroundColor",
                "borderColor", "textColor"
            ]) {
                trace(property + ": " + field[property]);
            }

            testEnum("type", ["dynamic", "input"], ["Input", "DYNAMIC"]);
            testEnum("antiAliasType", ["normal", "advanced"], ["Normal", "ADVANCED"]);
            testEnum("gridFitType", ["none", "pixel", "subpixel"], ["None", "Pixel", "subPixel", "SUBPIXEL"]);

            testNumber("sharpness", 5);
            testNumber("thickness", 5);
            testNumber("maxChars", 5);
            testNumber("backgroundColor", 5);
            testNumber("borderColor", 5);
            testNumber("textColor", 5);

            testRenderingProperties();
            testType();
            trace("// Done");
        }

        private static function testEnum(property:String, values:Array, invalid:Array):void {
            var tested:Array = values.concat(invalid, " " + values[0], "foo", "", 0, true, null, undefined);
            for each (var initial:String in values) {
                trace("// " + property + ", initially " + initial);
                for each (var value:* in tested) {
                    testValue(property, initial, value);
                }
            }
        }

        private static function testNumber(property:String, initial:Number):void {
            trace("// " + property);
            for each (var value:* in NUMBERS) {
                testValue(property, initial, value);
            }
        }

        private static function testValue(property:String, initial:*, value:*):void {
            var field:TextField = new TextField();
            field[property] = initial;
            var label:String = value is String ? "\"" + value + "\"" : String(value);
            try {
                field[property] = value;
                trace(label + ": " + field[property]);
            } catch (e:Error) {
                trace(label + ": " + field[property] + " " + Object(e).constructor);
                trace(e.getStackTrace());
            }
        }

        // Tests whether changing one property affects the other ones.
        private static function testRenderingProperties():void {
            trace("// antiAliasType, gridFitType, sharpness, thickness");
            var field:TextField = new TextField();
            field.sharpness = 100;
            field.thickness = -50;
            field.gridFitType = "subpixel";
            traceRendering(field);
            for each (var antiAliasType:String in ["advanced", "normal", "advanced"]) {
                field.antiAliasType = antiAliasType;
                traceRendering(field);
            }
            field.gridFitType = "none";
            traceRendering(field);
            field.sharpness = 0;
            traceRendering(field);
            field.antiAliasType = "normal";
            traceRendering(field);
            field.thickness = 10;
            traceRendering(field);
        }

        private static function traceRendering(field:TextField):void {
            trace(field.antiAliasType + " " + field.gridFitType + " " + field.sharpness + " " + field.thickness);
        }

        // Tests how the properties that affect interaction depend on each
        // other.
        private static function testType():void {
            trace("// type, selectable, tabEnabled, textInteractionMode");
            for each (var selectable:Boolean in [true, false]) {
                var field:TextField = new TextField();
                field.selectable = selectable;
                for each (var type:String in ["dynamic", "input", "dynamic"]) {
                    field.type = type;
                    trace(field.type + " " + field.selectable + " " + field.tabEnabled + " " + field.textInteractionMode);
                }
            }
        }
    }
}
