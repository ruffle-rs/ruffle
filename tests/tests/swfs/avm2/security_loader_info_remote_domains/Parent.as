package {
    import flash.display.Loader;
    import flash.display.LoaderInfo;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.net.URLRequest;
    import flash.system.Security;

    public class Parent extends Sprite {
        public function Parent() {
            load("http://127.0.0.1:18081/loader-info-domains/pixel.png", function(info:LoaderInfo):void {
                report("nested same origin", info);
                load("http://localhost:18081/loader-info-domains/child.swf", onChildLoad);
            });
        }

        private function onChildLoad(info:LoaderInfo):void {
            report("before grants", info);
            Security.allowDomain("localhost:18081");
            report("bare host and port", info);
            Security.allowDomain("http://localhost:18082/other.swf");
            report("full URL with different port", info);
            info.sharedEvents.dispatchEvent(new Event("grant"));
            report("after callback", info);

            load("http://localhost:18081/loader-info-domains/pixel.png", function(info:LoaderInfo):void {
                report("cross-origin image", info);
            });
        }

        private function load(url:String, complete:Function):void {
            var loader:Loader = new Loader();
            addChild(loader);
            loader.contentLoaderInfo.addEventListener(Event.COMPLETE, function(event:Event):void {
                complete(LoaderInfo(event.target));
            });
            loader.load(new URLRequest(url));
        }

        private function report(label:String, info:LoaderInfo):void {
            trace(label, info.sameDomain, info.childAllowsParent, info.parentAllowsChild);
        }
    }
}
