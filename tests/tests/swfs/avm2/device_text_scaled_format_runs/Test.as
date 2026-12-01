package {
    import flash.display.Sprite;
    import flash.geom.Rectangle;
    import flash.text.TextField;
    import flash.text.TextFormat;

    public class Test extends Sprite {
        public function Test() {
            trace("SCALED_FORMAT_RUNS_BEGIN");
            for each (var scale:Number in [1, 1.033, 1.25, 4.5]) {
                check(scale, 0, false);
                check(scale, 0, true);
                check(scale, 0.6, false);
                check(scale, 0.6, true);
            }
            trace("SCALED_FORMAT_RUNS_END");
        }

        private function check(scale:Number, spacing:Number, split:Boolean):void {
            var field:TextField = new TextField();
            field.width = 500;
            field.height = 60;
            field.embedFonts = false;

            var format:TextFormat = new TextFormat("TestFont", 17, 0);
            format.letterSpacing = spacing;
            field.defaultTextFormat = format;
            field.text = "abababababababab";

            if (split) {
                var color:TextFormat = new TextFormat();
                color.color = 0x800000;
                field.setTextFormat(color, 5, 11);
            }

            addChild(field);
            field.scaleX = field.scaleY = scale;

            trace("CASE scale=" + scale + " spacing=" + spacing + " split=" + split);
            trace("WIDTH " + field.textWidth);
            for each (var index:int in [0, 4, 5, 10, 11, 15]) {
                var bounds:Rectangle = field.getCharBoundaries(index);
                trace("CHAR " + index + " x=" + bounds.x + " w=" + bounds.width);
            }
            removeChild(field);
        }
    }
}
