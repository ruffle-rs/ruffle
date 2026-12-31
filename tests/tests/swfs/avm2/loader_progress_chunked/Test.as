package {
    import flash.display.Loader;
    import flash.display.LoaderInfo;
    import flash.display.MovieClip;
    import flash.events.Event;
    import flash.events.ProgressEvent;
    import flash.net.URLLoader;
    import flash.net.URLLoaderDataFormat;
    import flash.net.URLRequest;

    // A file that arrives in several chunks reports its 'progress' as the
    // data arrives, both in the events and in `bytesLoaded`/`bytesTotal`.
    // Without a known length, progress is still only reported once the
    // download completes (FP reports partial progress with bytesTotal=0).
    public class Test extends MovieClip {
        public function Test() {
            load("chunked", "child.swf?debug-chunk-size=300", function():void {
                load("no length", "child.swf?debug-chunk-size=300&debug-no-content-length", function():void {
                    urlLoad("urlloader chunked", "child.swf?debug-chunk-size=300", function():void {
                        urlLoad("urlloader no length", "child.swf?debug-chunk-size=300&debug-no-content-length", null);
                    });
                });
            });
        }

        private function load(name:String, url:String, next:Function):void {
            var loader:Loader = new Loader();
            var info:LoaderInfo = loader.contentLoaderInfo;
            info.addEventListener(ProgressEvent.PROGRESS, function(e:ProgressEvent):void {
                trace(name + " progress: " + e.bytesLoaded + " / " + e.bytesTotal
                    + " (loaderInfo: " + info.bytesLoaded + " / " + info.bytesTotal + ")");
            });
            info.addEventListener(Event.COMPLETE, function(e:Event):void {
                trace(name + " complete: " + info.bytesLoaded + " / " + info.bytesTotal);
                if (next != null) {
                    next();
                }
            });
            loader.load(new URLRequest(url));
        }

        private function urlLoad(name:String, url:String, next:Function):void {
            var loader:URLLoader = new URLLoader();
            loader.dataFormat = URLLoaderDataFormat.BINARY;
            loader.addEventListener(Event.OPEN, function(e:Event):void {
                trace(name + " open");
            });
            loader.addEventListener(ProgressEvent.PROGRESS, function(e:ProgressEvent):void {
                trace(name + " progress: " + e.bytesLoaded + " / " + e.bytesTotal
                    + " (urlLoader: " + loader.bytesLoaded + " / " + loader.bytesTotal + ")");
            });
            loader.addEventListener(Event.COMPLETE, function(e:Event):void {
                trace(name + " complete: " + loader.bytesLoaded + " / " + loader.bytesTotal
                    + ", data length " + loader.data.length);
                if (next != null) {
                    next();
                }
            });
            loader.load(new URLRequest(url));
        }
    }
}
