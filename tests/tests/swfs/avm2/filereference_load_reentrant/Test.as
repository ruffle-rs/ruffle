package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.KeyboardEvent;
    import flash.net.FileFilter;
    import flash.net.FileReference;
    import flash.ui.Keyboard;

    public class Test extends Sprite {
        private const first:FileReference = new FileReference();
        private const second:FileReference = new FileReference();
        private const pickerFilters:Array = [new FileFilter("debug-select-success", "*.txt")];

        private var firstSelected:Boolean;

        public function Test() {
            first.addEventListener(Event.SELECT, function(event:Event):void {
                firstSelected = true;
            });
            second.addEventListener(Event.SELECT, function(event:Event):void {
                first.load();
            });

            first.addEventListener(Event.COMPLETE, onFirstComplete);
            second.addEventListener(Event.OPEN, function(event:Event):void {
                trace("second OPEN");
            });
            second.addEventListener(Event.COMPLETE, function(event:Event):void {
                trace("second COMPLETE: " + second.data);
            });

            // In Flash Player, press Space and choose the same test.txt twice.
            stage.addEventListener(KeyboardEvent.KEY_DOWN, browseNext);
        }

        private function browseNext(event:KeyboardEvent):void {
            if (event.keyCode != Keyboard.SPACE) {
                return;
            }
            if (firstSelected) {
                stage.removeEventListener(KeyboardEvent.KEY_DOWN, browseNext);
                second.browse(pickerFilters);
            } else {
                first.browse(pickerFilters);
            }
        }

        private function onFirstComplete(event:Event):void {
            trace("first COMPLETE: " + first.data);
            second.load();
            trace("second load() returned");
        }
    }
}
