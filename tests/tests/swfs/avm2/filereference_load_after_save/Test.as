package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.KeyboardEvent;
    import flash.net.FileReference;
    import flash.ui.Keyboard;

    public class Test extends Sprite {
        private const file:FileReference = new FileReference();

        public function Test() {
            file.addEventListener(Event.COMPLETE, onSaveComplete);
            // In Flash Player, press Space and select a new file in a temporary directory.
            stage.addEventListener(KeyboardEvent.KEY_DOWN, startSave);
        }

        private function startSave(event:KeyboardEvent):void {
            if (event.keyCode != Keyboard.SPACE) {
                return;
            }
            stage.removeEventListener(KeyboardEvent.KEY_DOWN, startSave);
            file.save("Hello, World!", "debug-success.txt");
        }

        private function onSaveComplete(event:Event):void {
            file.removeEventListener(Event.COMPLETE, onSaveComplete);
            trace("save COMPLETE");
            try {
                file.load();
                trace("load() returned");
            } catch (error:Error) {
                trace("load() threw #" + error.errorID);
            }
        }
    }
}
