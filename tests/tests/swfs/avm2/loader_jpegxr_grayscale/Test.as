package {
    import flash.display.Bitmap;
    import flash.display.BitmapData;
    import flash.display.Loader;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.IOErrorEvent;
    import flash.net.URLRequest;

    public class Test extends Sprite {
        public function Test() {
            // The container declares 24-bit BGR, but the codestream only
            // contains a luma plane.
            var loader:Loader = new Loader();
            loader.contentLoaderInfo.addEventListener(Event.COMPLETE, function(event:Event):void {
                tracePixels(Bitmap(loader.content).bitmapData);
                trace("// Done");
            });
            loader.contentLoaderInfo.addEventListener(IOErrorEvent.IO_ERROR, function(event:IOErrorEvent):void {
                trace(event.text);
                trace("// Done");
            });
            loader.load(new URLRequest("image.jxr"));
        }

        private function tracePixels(bitmap:BitmapData):void {
            trace(bitmap.width + "x" + bitmap.height);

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
