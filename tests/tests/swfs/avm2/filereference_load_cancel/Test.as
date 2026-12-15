package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.KeyboardEvent;
    import flash.events.ProgressEvent;
    import flash.net.FileFilter;
    import flash.net.FileReference;
    import flash.ui.Keyboard;

    public class Test extends Sprite {
        private const scenarios:Array = [
            "retry while load is pending",
            "cancel before OPEN and retry",
            "cancel in first OPEN",
            "cancel in initial PROGRESS",
            "cancel in second OPEN",
            "cancel in final PROGRESS"
        ];
        // Keep the current file alive until its load events arrive.
        private var currentFile:FileReference;
        private var scenarioIndex:int = 0;

        public function Test() {
            // In Flash Player, press Space for each case and choose test.txt.
            stage.addEventListener(KeyboardEvent.KEY_DOWN, nextScenario);
        }

        private function nextScenario(event:KeyboardEvent):void {
            if (event.keyCode != Keyboard.SPACE) {
                return;
            }

            testLoad(scenarios[scenarioIndex++]);
            if (scenarioIndex == scenarios.length) {
                stage.removeEventListener(KeyboardEvent.KEY_DOWN, nextScenario);
            }
        }

        private function testLoad(scenario:String):void {
            trace("");
            trace(scenario);

            var file:FileReference = new FileReference();
            currentFile = file;
            var openCount:int = 0;

            function traceFile(label:String):void {
                trace(label + ": name=" + file.name + ", data=" + file.data);
            }

            function retryLoad():void {
                try {
                    file.load();
                    trace("second load() returned");
                } catch (error:Error) {
                    trace("second load() threw #" + error.errorID);
                }
            }

            file.addEventListener(Event.SELECT, function(event:Event):void {
                traceFile("SELECT");
                file.load();
                trace("load() returned");

                if (scenario == "cancel before OPEN and retry") {
                    file.cancel();
                    trace("cancel() returned");
                }
                if (scenario == "retry while load is pending" || scenario == "cancel before OPEN and retry") {
                    retryLoad();
                }
            });

            file.addEventListener(Event.OPEN, function(event:Event):void {
                traceFile("OPEN");
                openCount++;
                if ((openCount == 1 && scenario == "cancel in first OPEN")
                        || (openCount == 2 && scenario == "cancel in second OPEN")) {
                    file.cancel();
                    trace("cancel() returned");
                }
            });

            file.addEventListener(ProgressEvent.PROGRESS, function(event:ProgressEvent):void {
                traceFile("PROGRESS " + event.bytesLoaded + "/" + event.bytesTotal);
                if ((event.bytesLoaded == 0 && scenario == "cancel in initial PROGRESS")
                        || (event.bytesLoaded == event.bytesTotal && scenario == "cancel in final PROGRESS")) {
                    file.cancel();
                    trace("cancel() returned");
                }
            });

            file.addEventListener(Event.COMPLETE, function(event:Event):void {
                traceFile("COMPLETE");
                file.cancel();
                traceFile("after cancel() in COMPLETE");
            });

            file.addEventListener(Event.CANCEL, function(event:Event):void {
                trace("CANCEL");
            });

            trace("browse() returned " + file.browse([new FileFilter("debug-select-success", "*.txt")]));
        }
    }
}
