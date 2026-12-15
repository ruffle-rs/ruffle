package {
    import flash.display.Loader;
    import flash.display.LoaderInfo;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.net.URLRequest;
    import flash.system.Security;
    import flash.utils.ByteArray;

    public class Test extends Sprite {
        [Embed(source="child.swf", mimeType="application/octet-stream")]
        private static const ChildBytes:Class;
        [Embed(source="pixel.png", mimeType="application/octet-stream")]
        private static const ImageBytes:Class;

        private var frame:int;

        public function Test() {
            report("unloaded", new Loader().contentLoaderInfo);
            addEventListener(Event.ENTER_FRAME, onFrame);
        }

        private function onFrame(event:Event):void {
            if (++frame != 2) {
                return;
            }
            removeEventListener(Event.ENTER_FRAME, onFrame);
            report("root", loaderInfo);

            var domain:Object = {
                toString: function():String {
                    trace("coerce domain");
                    return "example.com";
                }
            };
            Security.allowDomain(null, undefined, 123, "", domain);
            Security.allowInsecureDomain("https://example.org/a.swf", "*.example.org");
            trace("domain methods returned");

            load("local SWF", "child.swf", function():void {
                load("local PNG", "pixel.png", function():void {
                    load("SWF bytes", new ChildBytes(), function():void {
                        load("PNG bytes", new ImageBytes(), function():void {});
                    });
                });
            });
        }

        private function load(label:String, source:*, next:Function):void {
            var loader:Loader = new Loader();
            addChild(loader);
            loader.contentLoaderInfo.addEventListener(Event.COMPLETE, function(event:Event):void {
                report(label, LoaderInfo(event.target));
                next();
            });
            if (source is ByteArray) {
                loader.loadBytes(source);
            } else {
                loader.load(new URLRequest(source));
            }
        }

        private function report(label:String, info:LoaderInfo):void {
            var results:Array = [];
            for each (var property:String in ["sameDomain", "childAllowsParent", "parentAllowsChild"]) {
                try {
                    results.push(info[property]);
                } catch (error:Error) {
                    results.push("#" + error.errorID);
                }
            }
            trace(label, results.join(" "));
        }
    }
}
