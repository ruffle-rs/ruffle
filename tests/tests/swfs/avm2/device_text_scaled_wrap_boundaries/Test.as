package {
    import flash.display.Sprite;
    import flash.text.TextField;
    import flash.text.TextFormat;

    public class Test extends Sprite {
        public function Test() {
            trace("DEVICE_WRAP_PIXEL_BOUNDARY_BEGIN");

            checkOrder(34, 1, "scale-first");
            checkOrder(34, 0.8, "scale-first");
            checkOrder(34, 0.8, "text-first");
            checkOrder(34, 0.8, "read-first");
            checkOrder(29, 1.25, "scale-first");
            checkOrder(29, 1.25, "text-first");
            checkOrder(29, 1.25, "read-first");

            for each (var width:Number in [139.2, 139.25, 139.3, 139.35, 139.4, 139.45, 139.5, 139.55, 139.6]) {
                checkFormatRuns(width, false);
                checkFormatRuns(width, true);
            }

            trace("DEVICE_WRAP_PIXEL_BOUNDARY_END");
        }

        private function makeField(parent:Sprite, width:Number):TextField {
            var field:TextField = new TextField();
            field.embedFonts = false;
            field.width = width;
            field.height = 90;
            field.multiline = true;
            field.wordWrap = true;
            field.defaultTextFormat = new TextFormat("TestFont", 17, 0);
            parent.addChild(field);
            return field;
        }

        private function checkOrder(width:Number, scale:Number, order:String):void {
            var parent:Sprite = new Sprite();
            addChild(parent);
            var field:TextField = makeField(parent, width);

            trace("CASE x-scale width=" + width + " scale=" + scale + " " + order);
            if (order == "scale-first") {
                parent.scaleX = scale;
            }
            field.text = "ab";
            if (order == "read-first") {
                trace("beforeScale lines=" + field.numLines + " firstLength=" +
                    field.getLineLength(0));
            }
            if (order != "scale-first") {
                parent.scaleX = scale;
            }
            report(field);
            removeChild(parent);
        }

        private function checkFormatRuns(width:Number, split:Boolean):void {
            var parent:Sprite = new Sprite();
            addChild(parent);
            parent.scaleX = parent.scaleY = 4.5;
            var field:TextField = makeField(parent, width);
            field.text = "ababababab";
            if (split) {
                var color:TextFormat = new TextFormat();
                color.color = 0x800000;
                field.setTextFormat(color, 5, 10);
            }
            trace("CASE format-runs width=" + width + " split=" + split);
            report(field);
            removeChild(parent);
        }

        private function report(field:TextField):void {
            var lines:int = field.numLines;
            trace("layout lines=" + lines + " firstLength=" + field.getLineLength(0));
            var lengths:Array = [];
            for (var line:int = 0; line < lines; ++line) {
                lengths.push(field.getLineLength(line));
            }
            trace("lineLengths " + lengths.join(","));
        }
    }
}
