package {
import flash.display.Sprite;
import flash.events.KeyboardEvent;
import flash.text.TextField;
import flash.text.TextFieldType;

// Shrinks the text of a focused text field below its selection, then
// copies the selection with Ctrl+C and pastes it into a second text field
// with Ctrl+V.
public class Test extends Sprite {
    private var source:TextField;
    private var target:TextField;

    public function Test() {
        source = new TextField();
        source.type = TextFieldType.INPUT;
        source.width = 200;
        addChild(source);

        target = new TextField();
        target.type = TextFieldType.INPUT;
        target.width = 200;
        target.y = 50;
        addChild(target);

        stage.focus = source;

        source.text = "hello world";
        source.setSelection(3, 9);
        source.text = "ab cd";
        trace("after shrink: text=" + source.text +
            " begin=" + source.selectionBeginIndex +
            " end=" + source.selectionEndIndex +
            " selectedText=" + source.selectedText);

        source.addEventListener(KeyboardEvent.KEY_UP, onSourceKeyUp);
        target.addEventListener(KeyboardEvent.KEY_UP, onTargetKeyUp);
    }

    private function onSourceKeyUp(event:KeyboardEvent):void {
        if (event.keyCode != 67) {
            return;
        }

        stage.focus = target;
    }

    private function onTargetKeyUp(event:KeyboardEvent):void {
        if (event.keyCode != 86) {
            return;
        }

        trace("pasted: " + target.text);
        trace("Done");
    }
}
}
