package {
    import flash.display.Sprite;
    import flash.display.StageAlign;
    import flash.display.StageScaleMode;
    import flash.text.TextField;
    import flash.text.TextFormat;

    [SWF(width="480", height="420", frameRate="24", backgroundColor="#FFFFFF")]
    public class Test extends Sprite {
        public function Test() {
            stage.scaleMode = StageScaleMode.NO_SCALE;
            stage.align = StageAlign.TOP_LEFT;
            stage.quality = "high";

            var offsets:Array = [0, 0.05, 0.15, 0.25, 0.35, 0.45,
                                 0.5, 0.55, 0.65, 0.75, 0.85, 0.95];
            for (var i:int = 0; i < offsets.length; i++) {
                var offset:Number = offsets[i];
                var y:Number = 10 + i * 34;
                addSample(16 + offset, y, 18, 1);
                // Compensate for the scaled two-pixel text-field gutter.
                addSample(249 + offset, y - 7, 4, 4.5);
            }
            // Expose only the glyph starts in the row at x offset 0.35.
            var cover:Sprite = new Sprite();
            cover.graphics.beginFill(0xFFFFFF);
            cover.graphics.drawRect(0, 0, 480, 152);
            cover.graphics.drawRect(0, 158, 480, 262);
            var start:int = 0;
            for (var glyph:int = 0; glyph < 6; glyph++) {
                var left:int = 256 + 28 * glyph;
                cover.graphics.drawRect(start, 152, left - start, 6);
                start = left + 7;
            }
            cover.graphics.drawRect(start, 152, 480 - start, 6);
            cover.graphics.endFill();
            addChild(cover);

            trace("device text fractional origin render ready");
        }

        private function addSample(x:Number, y:Number, size:Number, scale:Number):void {
            var field:TextField = new TextField();
            field.x = x;
            field.y = y;
            field.width = 210 / scale;
            field.height = 34 / scale;
            field.selectable = false;
            field.embedFonts = false;
            field.defaultTextFormat = new TextFormat("TestFont", size, 0);
            field.text = "abababababab";
            field.scaleX = field.scaleY = scale;
            addChild(field);
        }
    }
}
