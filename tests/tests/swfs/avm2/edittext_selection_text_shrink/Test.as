package {
import flash.display.Sprite;
import flash.text.TextField;
import flash.text.TextFieldType;

// Sets a selection in a focused text field, changes its text in various ways
// and traces the selection afterwards.
public class Test extends Sprite {
    private var tf:TextField;

    public function Test() {
        tf = new TextField();
        tf.type = TextFieldType.INPUT;
        addChild(tf);
        stage.focus = tf;

        run("text", function():void { tf.text = "ab"; });
        run("htmlText", function():void { tf.htmlText = "ab"; });
        run("replaceText", function():void { tf.replaceText(2, 11, ""); });
        run("text empty", function():void { tf.text = ""; });
        run("text same length", function():void { tf.text = "abcdefghijk"; });
        run("text longer", function():void { tf.text = "abcdefghijklmnop"; });

        trace("Done");
    }

    private function run(name:String, change:Function):void {
        var ranges:Array = [[11, 11], [3, 9], [9, 3], [1, 9], [1, 1]];
        for each (var range:Array in ranges) {
            tf.text = "hello world";
            tf.setSelection(range[0], range[1]);
            change();
            trace(name + " (" + range[0] + ", " + range[1] + "): text=" + tf.text +
                " begin=" + tf.selectionBeginIndex +
                " end=" + tf.selectionEndIndex +
                " caret=" + tf.caretIndex +
                " selectedText=" + tf.selectedText);
        }
    }
}
}
