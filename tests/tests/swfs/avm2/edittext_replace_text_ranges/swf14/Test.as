package {
    import flash.display.Sprite;
    import flash.text.TextField;
    import flash.text.TextFormat;

    // Tests how methods of TextField which take a range of characters handle
    // ranges which are empty, reversed or out of bounds.
    //
    // Every case uses a new text field with 6 characters, where characters 2
    // and 3 are selected and bold. The result shows the text (with bold text in
    // brackets), the selection and the caret.
    public class Test extends Sprite {
        private static const RANGES:Array = [
            [0, 0], [0, 1], [0, 6], [0, 7], [0, 100], [1, 5], [2, 4], [3, 3], [5, 6], [6, 6], [6, 7], [7, 7], [7, 8],
            [100, 200], [4, 2], [6, 0], [100, 0], [-1, -1], [-1, 0], [-1, 1], [-1, 6], [-1, 100], [0, -1], [2, -1],
            [6, -1], [100, -1], [-2, -1], [-100, 3], [3, -100], [int.MIN_VALUE, int.MAX_VALUE],
            [int.MAX_VALUE, int.MIN_VALUE], [int.MIN_VALUE, 0], [0, int.MAX_VALUE], [int.MAX_VALUE, int.MAX_VALUE]
        ];

        private var field:TextField;

        public function Test() {
            var range:Array;

            for each (var text:String in ["X", "", "XYZXYZXYZ"]) {
                trace("// replaceText with \"" + text + "\"");
                for each (range in RANGES) {
                    run(range.join(", "), function():void {
                        field.replaceText(range[0], range[1], text);
                    });
                }
            }

            trace("// replaceText in an empty text field");
            for each (range in RANGES) {
                run(range.join(", "), function():void {
                    field.text = "";
                    field.replaceText(range[0], range[1], "X");
                });
            }

            trace("// setSelection");
            for each (range in RANGES) {
                run(range.join(", "), function():void {
                    field.setSelection(range[0], range[1]);
                });
            }

            trace("// setTextFormat");
            var format:TextFormat = new TextFormat();
            format.bold = true;
            for each (range in RANGES) {
                run(range.join(", "), function():void {
                    field.setTextFormat(format, range[0], range[1]);
                });
            }

            trace("// getTextFormat");
            for each (range in RANGES) {
                run(range.join(", "), function():void {
                    trace("  bold: " + field.getTextFormat(range[0], range[1]).bold);
                });
            }

            trace("// replaceSelectedText and appendText");
            for each (range in [[0, 0], [0, 6], [2, 4], [4, 2], [6, 6]]) {
                run("replaceSelectedText, selected " + range.join(", "), function():void {
                    field.setSelection(range[0], range[1]);
                    field.replaceSelectedText("XY");
                });
                run("appendText, selected " + range.join(", "), function():void {
                    field.setSelection(range[0], range[1]);
                    field.appendText("XY");
                });
            }

            trace("// changes of the text");
            run("shorter text", function():void {
                field.text = "abc";
            });
            run("empty text", function():void {
                field.text = "";
            });
            run("longer text", function():void {
                field.text = "abcdefgh";
            });
            run("null", function():void {
                field.replaceText(0, 1, null);
            });
            run("replaceSelectedText with null", function():void {
                field.replaceSelectedText(null);
            });
            run("appendText with null", function():void {
                field.appendText(null);
            });
            run("newlines", function():void {
                field.replaceText(1, 2, "\n\r\n\r");
            });
        }

        private function run(name:String, callback:Function):void {
            field = new TextField();
            field.text = "abcdef";
            var bold:TextFormat = new TextFormat();
            bold.bold = true;
            field.setTextFormat(bold, 2, 4);
            field.setSelection(2, 4);

            try {
                callback();
                trace(name + ": " + state());
            } catch (e:Error) {
                trace(name + ": " + state());
                trace("  " + Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
        }

        private function state():String {
            var result:String = "";
            for (var i:int = 0; i < field.length; i++) {
                var char:String = field.text.charAt(i);
                if (char == "\r") {
                    char = "\\r";
                }
                result += field.getTextFormat(i, i + 1).bold ? "[" + char + "]" : char;
            }
            return result.split("][").join("") + ", selection " + field.selectionBeginIndex + "-" + field.selectionEndIndex + ", caret " + field.caretIndex;
        }
    }
}
