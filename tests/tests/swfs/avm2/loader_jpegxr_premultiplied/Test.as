package {
    import flash.display.Bitmap;
    import flash.display.BitmapData;
    import flash.display.Loader;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.IOErrorEvent;
    import flash.net.URLLoader;
    import flash.net.URLLoaderDataFormat;
    import flash.net.URLRequest;
    import flash.utils.ByteArray;

    public class Test extends Sprite {
        // The last byte of the pixel format GUID in the container.
        private static const PIXEL_FORMAT_OFFSET:uint = 23;
        private static const PIXEL_FORMAT_32BPP_PBGRA:uint = 0x10;

        // The byte of the codestream header with PREMULTIPLIED_ALPHA_FLAG.
        private static const HEADER_FLAGS_OFFSET:uint = 144;
        private static const PREMULTIPLIED_ALPHA_FLAG:uint = 0x02;

        private var image:ByteArray;

        // The container always declares premultiplied colors. The codestream has
        // its own declaration, which may disagree.
        private var codestreamDeclarations:Array = [false, true];

        public function Test() {
            var loader:URLLoader = new URLLoader();
            loader.dataFormat = URLLoaderDataFormat.BINARY;
            loader.addEventListener(Event.COMPLETE, function(event:Event):void {
                image = loader.data;
                loadNextCase();
            });
            loader.load(new URLRequest("image.jxr"));
        }

        private function loadNextCase():void {
            if (codestreamDeclarations.length == 0) {
                trace("// Done");
                return;
            }

            var codestreamPremultiplied:Boolean = codestreamDeclarations.shift();
            trace("// premultiplied in the codestream: " + codestreamPremultiplied);

            var loader:Loader = new Loader();
            loader.contentLoaderInfo.addEventListener(Event.COMPLETE, function(event:Event):void {
                tracePixels(Bitmap(loader.content).bitmapData);
                loadNextCase();
            });
            loader.contentLoaderInfo.addEventListener(IOErrorEvent.IO_ERROR, function(event:IOErrorEvent):void {
                trace(event.text);
                loadNextCase();
            });
            loader.loadBytes(createPremultipliedImage(codestreamPremultiplied));
        }

        private function createPremultipliedImage(codestreamPremultiplied:Boolean):ByteArray {
            var bytes:ByteArray = new ByteArray();
            bytes.writeBytes(image);
            bytes[PIXEL_FORMAT_OFFSET] = PIXEL_FORMAT_32BPP_PBGRA;

            if (codestreamPremultiplied) {
                bytes[HEADER_FLAGS_OFFSET] |= PREMULTIPLIED_ALPHA_FLAG;
            }

            return bytes;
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
