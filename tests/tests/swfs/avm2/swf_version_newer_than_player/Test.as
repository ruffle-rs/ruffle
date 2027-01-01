package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.text.TextField;
    import flash.utils.getDefinitionByName;

    // Uses features which depend on the SWF version, in a SWF that is newer
    // than the newest version supported by the player. Cases are labeled with
    // the SWF version they depend on.
    public class Test extends Sprite {
        public function Test() {
            test("SWF 11, decoding a sequence of 4 bytes", decodeSequence);
            test("SWF 13, sorting with fractional results", sortFractional);
            test("SWF 13, large font size", setLargeFont);
            test("SWF 21, children left after moving one to another XML", moveChild);

            // The functions above are called directly by this SWF. However,
            // parts of the player's API may be written in ActionScript too, and
            // stored in a SWF which is built into the player and has a version
            // of its own. When such a part calls a function that depends on the
            // SWF version, the caller is the player's SWF and not this one.
            //
            // There's no API to call a function this way, so use a function
            // that is likely to be written in ActionScript: the one on the
            // prototype, which only has to call the method with the same name
            // from the AS3 namespace.
            test("SWF 13, sorting with fractional results, through the prototype", sortFractionalPrototype);

            testClass("SWF 10", "flash.display.GraphicsEndFill");
            testClass("SWF 10", "flash.events.UncaughtErrorEvent");
            testClass("SWF 11", "flash.media.StageVideoAvailability");
            testClass("SWF 12", "flash.events.NetDataEvent");
            testClass("SWF 13", "flash.display.Stage3D");
            testClass("SWF 16", "flash.display.PNGEncoderOptions");
            testClass("SWF 17", "flash.system.Worker");
            testClass("SWF 18", "flash.concurrent.Mutex");

            loaderInfo.addEventListener(Event.INIT, function(event:Event):void {
                trace("loaderInfo.swfVersion: " + loaderInfo.swfVersion);
            });
        }

        private function decodeSequence():* {
            return decodeURI("%F0%9F%98%80").length;
        }

        private function sortFractional():* {
            return [3, 1, 2].sort(compareFractional);
        }

        private function sortFractionalPrototype():* {
            // Without "public", this would call the method from the AS3
            // namespace directly.
            return Array.prototype.public::sort.call([3, 1, 2], compareFractional);
        }

        private function compareFractional(a:*, b:*):Number {
            return (a - b) / 10;
        }

        private function setLargeFont():* {
            var field:TextField = new TextField();
            field.htmlText = "<font size='200'>text</font>";
            return field.getTextFormat(0, 1).size;
        }

        private function moveChild():* {
            var source:XML = <source><child/></source>;
            var target:XML = <target/>;
            target.appendChild(source.child[0]);
            return source.children().length();
        }

        private function test(label:String, run:Function):void {
            trace("// " + label);
            try {
                trace(run());
            } catch (e:Error) {
                trace(Object(e).constructor);
                trace(e.getStackTrace());
            }
        }

        private function testClass(label:String, name:String):void {
            trace("// " + label + ", " + name);
            try {
                trace(getDefinitionByName(name));
            } catch (e:Error) {
                trace(Object(e).constructor);
                trace(e.getStackTrace());
            }
        }
    }
}
