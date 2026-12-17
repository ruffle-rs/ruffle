package {
import flash.display.Sprite;
import flash.events.KeyboardEvent;
import flash.text.TextField;
import flash.text.TextFieldType;
import flash.ui.Keyboard;

// Shrinks the text of a focused text field below its caret position, then
// presses Ctrl+Left.
public class Test extends Sprite {
    private var tf:TextField;

    public function Test() {
        tf = new TextField();
        tf.type = TextFieldType.INPUT;
        tf.width = 200;
        addChild(tf);
        stage.focus = tf;

        tf.text = "hello world";
        tf.setSelection(11, 11);
        tf.text = "ab cd";
        traceSelection("after shrink");

        tf.addEventListener(KeyboardEvent.KEY_UP, onKeyUp);
    }

    private function onKeyUp(event:KeyboardEvent):void {
        if (event.keyCode != Keyboard.LEFT) {
            return;
        }

        traceSelection("after Ctrl+Left");
        trace("Done");
    }

    private function traceSelection(name:String):void {
        trace(name + ": text=" + tf.text +
            " begin=" + tf.selectionBeginIndex +
            " end=" + tf.selectionEndIndex +
            " caret=" + tf.caretIndex);
    }
}
}
