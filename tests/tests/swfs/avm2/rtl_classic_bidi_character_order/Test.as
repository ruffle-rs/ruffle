package {
    import flash.display.Sprite;
    import flash.display.StageAlign;
    import flash.display.StageScaleMode;
    import flash.text.TextField;
    import flash.text.TextFormat;

    [SWF(width="840", height="664", frameRate="24")]
    public class Test extends Sprite {
        public function Test() {
            stage.scaleMode = StageScaleMode.NO_SCALE;
            stage.align = StageAlign.TOP_LEFT;

            graphics.beginFill(0xFF00FF);
            graphics.drawRect(0, 0, 840, 664);
            graphics.endFill();

            graphics.beginFill(0xFFFFFF);
            graphics.drawRect(2, 2, 836, 660);
            graphics.endFill();

            var samples:Array = [
                ["LTR control", "ABC 123 XYZ"],
                ["Hebrew", "\u05e9\u05dc\u05d5\u05dd"],
                ["Mixed punctuation", "ABC (\u05e9\u05dc\u05d5\u05dd) 123!"],
                ["Multiple RTL runs", "ABC \u05d0\u05d1 12 DEF \u05d2\u05d3"],
                ["Combining marks", "\u05d0\u05b0\u05d1\u05b4\u05d2"],
                ["Unclosed RLE", "A\u202b\u05d0\u05d1 123"],
                ["One letter on each side", "\u05d0\ud83d\ude00\u05d1"],
                ["Two letters on each side", "\u05d0\u05d1\ud83d\ude00\u05d2\u05d3"],
                ["BMP smiley", "\u05d0\u05d1\u263a\u05d2\u05d3"],
                ["Emoji prefix", "\ud83d\ude00\u05d0\u05d1\u05d2\u05d3"],
                ["Mixed numbers and emoji", "\u05d0\u05d1 123 \ud83d\ude00 \u05d2\u05d3 456"],
                ["Space", "\u05d0\u05d1 \u05d2\u05d3"],
                ["Exclamation mark", "\u05d0\u05d1!\u05d2\u05d3"],
                ["Plus", "\u05d0\u05d1+\u05d2\u05d3"],
                ["Parentheses", "\u05d0\u05d1(X)\u05d2\u05d3"],
                ["Copyright", "\u05d0\u05d1\u00a9\u05d2\u05d3"],
                ["Euro", "\u05d0\u05d1\u20ac\u05d2\u05d3"],
                ["Hebrew and ASCII digits", "\u05d0\u05d1 123 456"],
                ["Hebrew and Arabic-Indic digits", "\u05d0\u05d1 123 \u0661\u0662\u0663"],
                ["Hebrew and Persian digits", "\u05d0\u05d1 123 \u06f1\u06f2\u06f3"],
                ["Nested RLE/LRE", "A\u202b\u05d0\u05d1\u202aXY\u202c\u05d2\u202cZ"],
                ["Nested RLO", "A\u202eBC\u202e123\u202cDE\u202cZ"],
                ["Arrow U+21FF", "\u05d0\u05d1\u21ff\u05d2\u05d3"],
                ["Symbol U+2600", "\u05d0\u05d1\u2600\u05d2\u05d3"]
            ];

            for (var i:int = 0; i < samples.length; i++) {
                var field:TextField = new TextField();

                field.x = 12 + (i % 2) * 410;
                field.y = 12 + int(i / 2) * 54;
                field.width = 400;
                field.height = 44;
                field.selectable = false;
                field.border = true;
                field.defaultTextFormat =
                    new TextFormat("DejaVu Sans", 22, 0x000000);

                field.text = samples[i][1];
                addChild(field);

                trace("case " + i + ": " + samples[i][0] +
                    ", length=" + field.length);
            }
        }
    }
}
