package {
    import flash.display.MovieClip;

    // Sets Stage properties that take enumerated strings to the documented
    // values, their case variants and invalid values, tracing the value read
    // back after each assignment. Values that would enter full screen are
    // not used.
    public class Test extends MovieClip {
        public function Test() {
            trace("// align");
            var aligns:Array = [
                "T", "B", "L", "R", "TL", "TR", "BL", "BR", "LT", "RB",
                "tl", "Tr", "TB", "LR", "TBLR", "tbbtlbltblbrllrbltlrtbl",
                "top", "bottom", "left", "right", "center", "X", "T X",
                "Ŕ", "ł", "", null, undefined
            ];
            trace(describe("align", stage.align));
            for each (var align:* in aligns) {
                stage.align = "TBLR";
                assign("align", align);
            }

            trace("// scaleMode");
            trace(describe("scaleMode", stage.scaleMode));
            var scaleModes:Array = [
                "noScale", "exactFit", "noBorder", "showAll",
                "NOSCALE", "noscale", "NoBorder", " noScale", "noScale ",
                "no_scale", "no scale", "invalid", "", null, undefined
            ];
            for each (var scaleMode:* in scaleModes) {
                assign("scaleMode", scaleMode);
            }

            trace("// displayState");
            trace(describe("displayState", stage.displayState));
            for each (var displayState:* in ["normal", "NORMAL", "Normal", " normal", "invalid", "", null, undefined]) {
                assign("displayState", displayState);
            }

            trace("// showDefaultContextMenu");
            trace(describe("showDefaultContextMenu", stage.showDefaultContextMenu));
            for each (var show:* in [false, true]) {
                assign("showDefaultContextMenu", show);
            }

            trace("// stageWidth and stageHeight");
            stage.scaleMode = "showAll";
            assign("stageWidth", 100);
            assign("stageHeight", 50);
        }

        private function assign(name:String, value:*):void {
            try {
                stage[name] = value;
                trace(describe(name, value) + " -> " + describe(name, stage[name]));
            } catch (e:Error) {
                trace(describe(name, value) + " -> " + Object(e).constructor);
                trace(e.getStackTrace());
            }
        }

        private function describe(name:String, value:*):String {
            if (value is String) {
                return name + "=\"" + escape(value) + "\"";
            }
            return name + "=" + value;
        }
    }
}
