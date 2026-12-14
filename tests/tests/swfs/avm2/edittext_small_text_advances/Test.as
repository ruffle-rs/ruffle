package {
import flash.display.Sprite;
import flash.geom.Rectangle;
import flash.text.TextField;
import flash.text.TextFieldAutoSize;
import flash.text.TextFormat;

// SmallTextFont and PlainFont are the same font, except that SmallTextFont
// has the SmallText flag set. Both are defined in test.swfasm, along with the
// csm* text fields and their CSMTextSettings tags.
public class Test extends Sprite {
    public var csmSmallTextAdvancedNone:TextField;
    public var csmPlainAdvancedNone:TextField;
    public var csmSmallTextAdvancedPixel:TextField;
    public var csmPlainAdvancedPixel:TextField;
    public var csmSmallTextNormal:TextField;
    public var csmPlainNormal:TextField;

    private var nextY:Number = 0;

    public function Test() {
        trace("// Glyph advances");
        for each (var font:String in ["SmallTextFont", "PlainFont"]) {
            for each (var size:Number in [7, 10, 15, 20]) {
                for each (var text:String in ["aaaaaaaaaa", "abcd abcd"]) {
                    report(font + " " + size + " '" + text + "'", field(font, size, text));
                }
            }
        }

        trace("// letterSpacing");
        for each (var spacing:Number in [0.3, 0.5, 1.5, -0.5, -1]) {
            report("SmallTextFont 20 letterSpacing " + spacing, field("SmallTextFont", 20, "aaaaaaaaaa", spacing));
            report("PlainFont 20 letterSpacing " + spacing, field("PlainFont", 20, "aaaaaaaaaa", spacing));
        }

        trace("// kerning");
        report("SmallTextFont 20 kerning", field("SmallTextFont", 20, "kkkkkkkkkk", null, true));
        report("SmallTextFont 20 kerning letterSpacing 0.45", field("SmallTextFont", 20, "kkkkkkkkkk", 0.45, true));
        report("PlainFont 20 kerning", field("PlainFont", 20, "kkkkkkkkkk", null, true));

        trace("// Two formats in one line");
        var sizes:TextField = field("SmallTextFont", 10, "aaaaaaaaaa");
        sizes.setTextFormat(new TextFormat(null, 20), 5, 10);
        report("SmallTextFont 10 then 20", sizes);
        var fonts:TextField = field("SmallTextFont", 20, "aaaaaaaaaa");
        fonts.setTextFormat(new TextFormat("PlainFont"), 5, 10);
        report("SmallTextFont then PlainFont 20", fonts);

        trace("// Scaled field");
        for each (font in ["SmallTextFont", "PlainFont"]) {
            var scaled:TextField = field(font, 10, "aaaaaaaaaa");
            scaled.scaleX = 2;
            scaled.scaleY = 2;
            report(font + " 10 scale 2", scaled);
        }

        trace("// autoSize");
        for each (font in ["SmallTextFont", "PlainFont"]) {
            var auto:TextField = field(font, 10, "aaaaaaaaaa");
            auto.autoSize = TextFieldAutoSize.LEFT;
            trace(font + " 10 autoSize: width " + auto.width);
        }

        trace("// getCharBoundaries");
        for each (font in ["SmallTextFont", "PlainFont"]) {
            var chars:TextField = field(font, 20, "abcd");
            for (var i:int = 0; i < chars.length; i++) {
                var bounds:Rectangle = chars.getCharBoundaries(i);
                trace(font + " 20 'abcd' char " + i + ": x " + bounds.x + ", width " + bounds.width);
            }
        }

        trace("// antiAliasType advanced");
        for each (font in ["SmallTextFont", "PlainFont"]) {
            for each (size in [10, 20]) {
                report(font + " " + size + " advanced", field(font, size, "aaaaaaaaaa", null, null, "advanced"));
            }
        }

        trace("// antiAliasType set after the text");
        for each (font in ["SmallTextFont", "PlainFont"]) {
            var changed:TextField = field(font, 10, "aaaaaaaaaa");
            changed.antiAliasType = "advanced";
            reportChar9(font + " 10 set to advanced", changed);
            changed.text = "";
            changed.text = "aaaaaaaaaa";
            reportChar9(font + " 10 set to advanced, then text cleared and set again", changed);
            changed.antiAliasType = "normal";
            reportChar9(font + " 10 set back to normal", changed);
        }
        var scrolled:TextField = field("SmallTextFont", 10, "a\na\na\na\na\na\na\na");
        scrolled.multiline = true;
        scrolled.height = 30;
        scrolled.scrollV = 3;
        trace("SmallTextFont 10 scrolled: scrollV " + scrolled.scrollV);
        scrolled.antiAliasType = "advanced";
        trace("SmallTextFont 10 scrolled, set to advanced: scrollV " + scrolled.scrollV);

        trace("// CSMTextSettings");
        report("SmallTextFont 10 advanced gridFit none", csmSmallTextAdvancedNone);
        report("PlainFont 10 advanced gridFit none", csmPlainAdvancedNone);
        report("SmallTextFont 10 advanced gridFit pixel", csmSmallTextAdvancedPixel);
        report("PlainFont 10 advanced gridFit pixel", csmPlainAdvancedPixel);
        report("SmallTextFont 10 normal", csmSmallTextNormal);
        report("PlainFont 10 normal", csmPlainNormal);
    }

    private function field(font:String, size:Number, text:String, letterSpacing:* = null, kerning:* = null, antiAliasType:String = null):TextField {
        var tf:TextField = new TextField();
        tf.embedFonts = true;
        if (antiAliasType != null) {
            tf.antiAliasType = antiAliasType;
        }
        tf.width = 400;
        tf.height = size + 8;
        tf.y = nextY;
        nextY += size + 2;
        var format:TextFormat = new TextFormat(font, size);
        if (letterSpacing != null) {
            format.letterSpacing = letterSpacing;
        }
        if (kerning != null) {
            format.kerning = kerning;
        }
        tf.defaultTextFormat = format;
        tf.text = text;
        addChild(tf);
        return tf;
    }

    private function report(label:String, tf:TextField):void {
        trace(label + ": textWidth " + tf.textWidth + ", line width " + tf.getLineMetrics(0).width);
    }

    private function reportChar9(label:String, tf:TextField):void {
        trace(label + ": textWidth " + tf.textWidth + ", char 9 x " + tf.getCharBoundaries(9).x);
    }
}
}
