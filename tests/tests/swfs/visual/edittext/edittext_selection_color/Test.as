// Compile with:
//   mxmlc -static-link-runtime-shared-libraries -output test.swf Test.as
//
// This test renders seven input text fields with the same text and the
// same selection (`setSelection(2, 9)`, with `alwaysShowSelection`), each
// with a different color or display setting, to check how the selection
// box and the selected text are drawn on top of them.
//
// The test goes through eight states:
//   - `unfocused`: no field has focus;
//   - `focused_1` to `focused_7`: only field N has focus.
// Each state is captured with `fscommand("captureImage", ...)`, so every
// field is checked both with and without focus. The capture name is the
// runtime plus the state name, e.g. `flash.focused_3` or `air.focused_3`
// (`Capabilities.playerType` is "Desktop" in AIR), because the Flash
// Player and AIR subtests compare against different images.
//
// The test advances to the next state every FRAMES_PER_STATE frames and
// stops at the last one. Pressing SPACE also advances to the next state
// (wrapping around after the last one) and stops the automatic advance,
// so each state can be shown in Flash Player or AIR for as long as
// needed, e.g. to take its screenshot. Typed text is ignored, so the
// key press doesn't change the text of the focused field.
package {
    import flash.display.BlendMode;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.KeyboardEvent;
    import flash.events.TextEvent;
    import flash.filters.GlowFilter;
    import flash.geom.ColorTransform;
    import flash.system.Capabilities;
    import flash.system.fscommand;
    import flash.text.TextField;
    import flash.text.TextFormat;
    import flash.ui.Keyboard;

    [SWF(width="400", height="430", backgroundColor="#FFFFFF", frameRate="30")]
    public class Test extends Sprite {
        [Embed(source="TestFont.ttf", fontName="TestFont", embedAsCFF="false", unicodeRange="U+0020,U+0061-U+0064")]
        private var testFont:Class;

        private static const STATES:Array = [
            "unfocused",
            "focused_1",
            "focused_2",
            "focused_3",
            "focused_4",
            "focused_5",
            "focused_6",
            "focused_7"
        ];
        private static const FRAMES_PER_STATE:int = 30;
        private static const CAPTURE_FRAME:int = 2;

        private var runtime:String;
        private var fields:Array = [];
        private var state:int = 0;
        private var framesInState:int = 0;
        private var autoAdvance:Boolean = true;

        public function Test() {
            stage.scaleMode = "noScale";
            stage.align = "TL";
            runtime = Capabilities.playerType == "Desktop" ? "air" : "flash";

            // Yellow strip behind field 5.
            graphics.beginFill(0xFFCC00);
            graphics.drawRect(0, 240, 400, 50);
            graphics.endFill();

            // 1: black text, no background.
            add(10, 0x000000, false, 0);

            // 2: white text, #202020 background.
            add(70, 0xFFFFFF, true, 0x202020);

            // 3: red text, no background.
            add(130, 0xFF0000, false, 0);

            // 4: black text, no background, green GlowFilter.
            add(190, 0x000000, false, 0).filters = [new GlowFilter(0x00FF00, 1, 8, 8, 4)];

            // 5: black text, no background, Multiply blend mode over the
            // yellow strip.
            add(250, 0x000000, false, 0).blendMode = BlendMode.MULTIPLY;

            // 6: black text, no background, alpha 0.5.
            add(310, 0x000000, false, 0).alpha = 0.5;

            // 7: black text, no background, color transform that halves
            // red and blue, removes green and adds 128 to red.
            add(370, 0x000000, false, 0).transform.colorTransform = new ColorTransform(0.5, 0, 0.5, 1, 128, 0, 0, 0);

            enterState(0);
            addEventListener(Event.ENTER_FRAME, onEnterFrame);
            stage.addEventListener(KeyboardEvent.KEY_DOWN, onKeyDown);
        }

        private function add(y:Number, color:uint, background:Boolean, backgroundColor:uint):TextField {
            var field:TextField = new TextField();
            field.x = 10;
            field.y = y;
            field.width = 380;
            field.height = 44;
            field.embedFonts = true;
            field.defaultTextFormat = new TextFormat("TestFont", 30, color);
            field.text = "abcd abcd abcd";
            field.background = background;
            field.backgroundColor = backgroundColor;
            field.alwaysShowSelection = true;
            field.type = "input";
            field.addEventListener(TextEvent.TEXT_INPUT, function(e:TextEvent):void {
                e.preventDefault();
            });
            addChild(field);
            fields.push(field);

            return field;
        }

        private function enterState(newState:int):void {
            state = newState;
            framesInState = 0;
            stage.focus = state == 0 ? null : fields[state - 1];

            for each (var field:TextField in fields) {
                field.setSelection(2, 9);
            }
        }

        private function onEnterFrame(e:Event):void {
            framesInState++;

            if (framesInState == CAPTURE_FRAME) {
                fscommand("captureImage", runtime + "." + STATES[state]);
            }

            if (autoAdvance && framesInState == FRAMES_PER_STATE && state < STATES.length - 1) {
                enterState(state + 1);
            }
        }

        private function onKeyDown(e:KeyboardEvent):void {
            if (e.keyCode == Keyboard.SPACE) {
                autoAdvance = false;
                enterState((state + 1) % STATES.length);
            }
        }
    }
}
