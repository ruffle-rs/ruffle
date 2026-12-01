package {
    import flash.display.Sprite;
    import flash.display.StageAlign;
    import flash.display.StageScaleMode;
    import flash.text.TextField;
    import flash.text.TextFormat;

    [SWF(width="480", height="400", frameRate="24", backgroundColor="#FFFFFF")]
    public class Test extends Sprite {
        public function Test() {
            stage.scaleMode = StageScaleMode.NO_SCALE;
            stage.align = StageAlign.TOP_LEFT;

            var scales:Array = [0.9, 0.92, 0.94, 0.95, 0.96, 0.98,
                                1, 1.2, 1.22, 1.24, 1.25];
            for (var row:int = 0; row < scales.length; row++) {
                var scale:Number = scales[row];
                var y:int = 12 + 34 * row;
                addSample(16, y, 17 * scale, 1);
                addSample(256, y, 17, scale);
            }

            trace("canvas device text scale render ready");
        }

        private function addSample(x:int, y:int, size:Number, scale:Number):void {
            var field:TextField = new TextField();
            field.x = x;
            field.y = y;
            field.width = 224 / scale;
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
