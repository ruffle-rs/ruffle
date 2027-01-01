package {
    import flash.display.Bitmap;
    import flash.display.BitmapData;
    import flash.display.Loader;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.IOErrorEvent;
    import flash.net.URLRequest;

    public class Test extends Sprite {
        // The containers declare 24-bit BGR and 32-bit BGRA, but the codestreams
        // only contain a luma plane.
        private var images:Array = ["image.jxr", "image_alpha.jxr"];

        public function Test() {
            loadNextImage();
        }

        private function loadNextImage():void {
            if (images.length == 0) {
                trace("// Done");
                return;
            }

            var image:String = images.shift();
            trace("// " + image);

            var loader:Loader = new Loader();
            loader.contentLoaderInfo.addEventListener(Event.COMPLETE, function(event:Event):void {
                tracePixels(Bitmap(loader.content).bitmapData);
                loadNextImage();
            });
            loader.contentLoaderInfo.addEventListener(IOErrorEvent.IO_ERROR, function(event:IOErrorEvent):void {
                trace(event.text);
                loadNextImage();
            });
            loader.load(new URLRequest(image));
        }

        private function tracePixels(bitmap:BitmapData):void {
            trace(bitmap.width + "x" + bitmap.height + ", transparent: " + bitmap.transparent);

            for (var y:int = 0; y < bitmap.height; y += 5) {
                var row:Array = [];

                for (var x:int = 0; x < bitmap.width; x += 5) {
                    row.push(bitmap.getPixel32(x, y).toString(16));
                }

                trace(row.join(" "));
            }
        }
    }
}
