package {
import flash.display.MovieClip;
import flash.display.Sprite;
import flash.display.StageAlign;
import flash.display.StageScaleMode;
import flash.events.Event;
import flash.events.MouseEvent;
import flash.text.TextField;
import flash.text.TextFormat;

[SWF(width="300", height="80")]
public class Test extends MovieClip {
    [Embed(source="NotoSans.ttf", fontName="Noto Sans", embedAsCFF="false", unicodeRange="U+0020,U+0078,U+0030-U+0039")]
    private var notoSans:Class;

    private var text:TextField;
    private var wheelCount:int;
    private var wheelDelta:int;
    private var scrollCount:int;

    public function Test() {
        stage.scaleMode = StageScaleMode.NO_SCALE;
        stage.align = StageAlign.TOP_LEFT;

        text = new TextField();
        text.width = 140;
        text.height = 60;
        text.border = true;
        text.embedFonts = true;
        text.multiline = true;
        text.defaultTextFormat = new TextFormat("Noto Sans", 12);
        text.text = "xxxx 1\nxxxx 2\nxxxx 3\nxxxx 4\nxxxx 5\nxxxx 6\nxxxx 7\nxxxx 8\nxxxx 9\nxxxx 10\nxxxx 11\nxxxx 12\nxxxx 13";
        addChild(text);

        trace("default enabled=" + text.mouseWheelEnabled + " scrollV=" + text.scrollV);
        testCoercion();
        text.mouseWheelEnabled = false;
        var other:TextField = new TextField();
        trace("disabled enabled=" + text.mouseWheelEnabled + " other=" + other.mouseWheelEnabled);
        other.mouseWheelEnabled = false;

        // Set scrollV before counting scroll events from wheel input.
        text.scrollV = 3;
        trace("programmatic scrollV=" + text.scrollV);
        trace("room for three lines=" + (text.maxScrollV >= text.scrollV + 3));

        text.addEventListener(MouseEvent.MOUSE_WHEEL, function(event:MouseEvent):void {
            wheelCount++;
            wheelDelta = event.delta;
        });
        text.addEventListener(Event.SCROLL, function(event:Event):void {
            scrollCount++;
        });

        // Moving off the field lets Flash finish processing the preceding wheel event.
        addCheckpoint(150, function(event:MouseEvent):void {
            report("disabled");
            wheelCount = 0;
            wheelDelta = 0;
            scrollCount = 0;
            text.mouseWheelEnabled = true;
            trace("reenabled enabled=" + text.mouseWheelEnabled + " other=" + other.mouseWheelEnabled);
        });
        addCheckpoint(225, function(event:MouseEvent):void {
            report("reenabled");
        });
    }

    private function testCoercion():void {
        // Use a late-bound receiver so the setter coerces the arguments at runtime.
        var field:Object = text;
        for each (var entry:Array in [["0", 0], ["1", 1], ["null", null], ["\"false\"", "false"], ["\"\"", ""]]) {
            field.mouseWheelEnabled = entry[1];
            trace("coerce " + entry[0] + "=" + field.mouseWheelEnabled);
        }
    }

    private function addCheckpoint(x:int, listener:Function):void {
        var area:Sprite = new Sprite();
        area.x = x;
        area.graphics.beginFill(0xDDDDDD);
        area.graphics.drawRect(0, 0, 65, 60);
        area.graphics.endFill();
        area.addEventListener(MouseEvent.ROLL_OVER, listener);
        addChild(area);
    }

    private function report(phase:String):void {
        trace(phase + " scrollV=" + text.scrollV +
            " MOUSE_WHEEL count=" + wheelCount + " delta=" + wheelDelta +
            " SCROLL count=" + scrollCount);
    }
}
}
