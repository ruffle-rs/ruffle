package {
    import flash.display.Loader;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.net.URLLoader;
    import flash.net.URLLoaderDataFormat;
    import flash.net.URLRequest;
    import flash.net.URLVariables;
    import flash.system.System;

    public class Test extends Sprite {
        private var loader:URLLoader = new URLLoader();
        private var movies:Array = ["avm2.swf", "avm1.swf"];
        private var cases:Array = [
            ["gbk_vars.txt", false, URLLoaderDataFormat.TEXT],
            ["gbk_vars.txt", false, URLLoaderDataFormat.VARIABLES],
            ["gbk_vars.txt", true, URLLoaderDataFormat.TEXT],
            ["gbk_vars.txt", true, URLLoaderDataFormat.VARIABLES],
            ["gbk_vars.txt", false, URLLoaderDataFormat.TEXT, Event.OPEN],
            ["utf16le.txt", true, URLLoaderDataFormat.TEXT]
        ];

        public function Test() {
            trace("default", System.useCodePage);
            loader.addEventListener(Event.COMPLETE, onComplete);
            loadNext();
        }

        private function loadNext():void {
            var test:Array = cases.shift();
            System.useCodePage = test[1];
            loader.dataFormat = test[2];
            if (test[3] == Event.OPEN) {
                loader.addEventListener(Event.OPEN, onOpen);
            }
            loader.load(new URLRequest(test[0]));
        }

        private function onOpen(event:Event):void {
            loader.removeEventListener(Event.OPEN, onOpen);
            trace("open", System.useCodePage);
            System.useCodePage = true;
        }

        private function onComplete(event:Event):void {
            if (loader.dataFormat == URLLoaderDataFormat.VARIABLES) {
                // Flash also applies the code page in unescapeMultiByte, unlike Ruffle.
                var expected:URLVariables = new URLVariables("msg=你好世界这是一段用于测试编码探测的中文文本");
                trace("variables", System.useCodePage, loader.data.msg == expected.msg);
            } else {
                trace("text", System.useCodePage, loader.data);
            }
            if (cases.length) {
                loadNext();
            } else {
                loadMovie();
            }
        }

        private function loadMovie():void {
            var movie:Loader = new Loader();
            addChild(movie);
            System.useCodePage = true;
            movie.load(new URLRequest(movies[0]));
            addEventListener(Event.ENTER_FRAME, checkMovie);
        }

        private function checkMovie(event:Event):void {
            // AVM1 frame scripts can run after COMPLETE, so wait for the child to write back.
            if (System.useCodePage) {
                return;
            }
            removeEventListener(Event.ENTER_FRAME, checkMovie);
            trace("parent after", movies.shift(), System.useCodePage);
            if (movies.length) {
                loadMovie();
            }
        }
    }
}
