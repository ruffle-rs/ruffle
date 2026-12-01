package {
    import flash.display.Sprite;
    import flash.text.TextField;
    import flash.text.TextFormat;

    public class Test extends Sprite {
        public function Test() {
            trace("WRAP_NONUNIFORM_BEGIN");
            probe(2854, 4.4, true, false);
            probe(2854, 4.4, true, true);
            probe(2730, 4.6, true, false);
            probe(2730, 4.6, true, true);
            trace("WRAP_NONUNIFORM_END");
        }

        private function probe(twips:int, sx:Number, scaleFirst:Boolean,
                               split:Boolean):void {
            var parent:Sprite = new Sprite();
            var field:TextField = new TextField();
            addChild(parent);
            parent.addChild(field);
            field.width = twips / 20;
            field.height = 100;
            field.wordWrap = true;
            field.multiline = true;
            field.defaultTextFormat = new TextFormat("TestFont", 17);

            if (scaleFirst) {
                parent.scaleX = sx;
                parent.scaleY = 4.5;
            }

            field.text = "ababababab";
            if (split) {
                var format:TextFormat = new TextFormat();
                format.color = 0xFF0000;
                field.setTextFormat(format, 5, 10);
            }

            if (!scaleFirst) {
                parent.scaleX = sx;
                parent.scaleY = 4.5;
            }

            var lengths:Array = [];
            var count:int = field.numLines;
            for (var line:int = 0; line < count; line++) {
                lengths.push(field.getLineLength(line));
            }

            trace("sx=" + sx + " sy=4.5 scaleFirst=" + scaleFirst
                + " split=" + split + " width=" + twips / 20
                + " lines=" + count + " lengths=" + lengths.join(","));
            removeChild(parent);
        }
    }
}
