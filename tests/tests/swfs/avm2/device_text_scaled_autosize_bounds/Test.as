package {
    import flash.display.Sprite;
    import flash.geom.Rectangle;
    import flash.text.TextField;
    import flash.text.TextFormat;

    public class Test extends Sprite {
        private static const SAMPLE:String =
            "abababababababab";

        public function Test() {
            trace("TESTFONT_DEVICE_AUTOSIZE_BEGIN");
            for each (var scale:Number in [1, 1.033, 1.2]) {
                check("field.width", scale);
                check("parent.width", scale);
                check("getBounds", scale);
                check("getRect", scale);
            }
            trace("TESTFONT_DEVICE_AUTOSIZE_END");
        }

        private function check(api:String, scale:Number):void {
            var parent:Sprite = new Sprite();
            addChild(parent);

            var field:TextField = new TextField();
            field.width = 450;
            field.height = 40;
            field.embedFonts = false;
            field.defaultTextFormat = new TextFormat("TestFont", 17);
            field.autoSize = "left";
            field.text = SAMPLE;
            parent.addChild(field);

            var beforeScale:String = measure(api, parent, field);
            parent.scaleX = parent.scaleY = scale;
            var first:String = measure(api, parent, field);
            var textWidth:Number = field.textWidth;
            var after:String = measure(api, parent, field);

            trace("CASE " + api + " scale=" + scale);
            trace("beforeScale " + beforeScale);
            trace("first " + first);
            trace("textWidth " + textWidth);
            trace("afterTextWidth " + after);

            removeChild(parent);
        }

        private function measure(api:String, parent:Sprite, field:TextField):String {
            if (api == "field.width") {
                return "width=" + field.width;
            }
            if (api == "parent.width") {
                return "width=" + parent.width;
            }
            var bounds:Rectangle = api == "getBounds"
                ? parent.getBounds(parent)
                : parent.getRect(parent);
            return "left=" + bounds.left + " right=" + bounds.right
                + " width=" + bounds.width;
        }
    }
}
