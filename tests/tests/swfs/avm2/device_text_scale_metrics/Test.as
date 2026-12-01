package {
    import flash.display.Sprite;
    import flash.display.StageAlign;
    import flash.display.StageScaleMode;
    import flash.geom.Rectangle;
    import flash.text.TextField;
    import flash.text.TextFormat;

    [SWF(width="700", height="200", frameRate="30", backgroundColor="#FFFFFF")]
    public class Test extends Sprite {
        private static const SAMPLE:String =
            "abababababababab";

        public function Test() {
            stage.scaleMode = StageScaleMode.NO_SCALE;
            stage.align = StageAlign.TOP_LEFT;
            trace("TESTFONT_DEVICE_SCALE_METRICS_BEGIN");

            for each (var scale:Number in [
                0.5, 0.969, 0.970, 0.971, 0.999, 1.0, 1.001,
                1.029, 1.030, 1.032, 1.033, 1.034,
                1.088, 1.089, 1.2, 1.25, 2.0
            ]) {
                var uniform:TextField = makeField(SAMPLE);
                uniform.scaleX = uniform.scaleY = scale;
                report("uniform " + scale, uniform, scale == 1.033);
            }

            var xOnly:TextField = makeField(SAMPLE);
            xOnly.scaleX = 1.033;
            report("x only", xOnly);

            var yOnly:TextField = makeField(SAMPLE);
            yOnly.scaleY = 1.033;
            report("y only", yOnly);

            var nested:TextField = makeField(SAMPLE);
            nested.parent.scaleX = nested.parent.scaleY = 1.033;
            report("parent scaling", nested);

            var combined:TextField = makeField(SAMPLE);
            combined.scaleX = combined.scaleY = 0.5;
            combined.parent.scaleX = combined.parent.scaleY = 2;
            report("parent and child net 1x", combined);

            var changing:TextField = makeField(SAMPLE);
            report("change 1x before", changing);
            changing.scaleX = changing.scaleY = 1.033;
            report("change scaled", changing);
            changing.scaleX = changing.scaleY = 1;
            report("change back to 1x", changing);

            var firstRead:TextField = makeField(SAMPLE);
            firstRead.scaleX = firstRead.scaleY = 1.033;
            reportChar(firstRead, 0, "bounds before textWidth");
            report("bounds-first field", firstRead);

            scaledCase("empty", "");
            scaledCase("one glyph", "a");
            scaledCase("alternating glyphs", "abababab");
            trace("TESTFONT_DEVICE_SCALE_METRICS_END");
        }

        private function scaledCase(
            name:String, text:String, kerning:Boolean = false,
            align:String = "left", wrap:Boolean = false
        ):void {
            var field:TextField = makeField(text, kerning, align, wrap);
            report(name + " at 1x", field);
            field.scaleX = field.scaleY = 1.033;
            report(name + " scaled", field);
        }

        private function makeField(
            text:String, kerning:Boolean = false,
            align:String = "left", wrap:Boolean = false
        ):TextField {
            var container:Sprite = new Sprite();
            addChild(container);

            var field:TextField = new TextField();
            field.width = wrap ? 35 : 650;
            field.height = 100;
            field.embedFonts = false;
            field.multiline = wrap;
            field.wordWrap = wrap;

            var format:TextFormat = new TextFormat("TestFont", 17);
            format.kerning = kerning;
            format.align = align;
            field.defaultTextFormat = format;
            field.text = text;
            container.addChild(field);
            return field;
        }

        private function report(name:String, field:TextField, all:Boolean = false):void {
            trace("CASE " + name);
            trace("METRICS textWidth=" + field.textWidth + " lines=" + field.numLines);
            var length:int = field.length;
            for (var i:int = 0; i < length; i++) {
                if (all || i < 2 || i == int(length / 2) || i >= length - 2) {
                    reportChar(field, i, "CHAR " + i);
                }
            }
        }

        private function reportChar(field:TextField, index:int, label:String):void {
            var bounds:Rectangle = field.getCharBoundaries(index);
            trace(label + (bounds
                ? " x=" + bounds.x
                    + " w=" + bounds.width
                : " null"));
        }
    }
}
