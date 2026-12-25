package {
    import flash.display.Bitmap;
    import flash.display.BitmapData;
    import flash.display.Sprite;
    import flash.geom.Point;
    import flash.geom.Rectangle;

    // BitmapData.threshold with all operations, moved in all directions, with the bitmap
    // itself or another one as the source.
    public class Test extends Sprite {
        public function Test() {
            testAll();
            testAll(4, 4);
            testAll(6, 5);
            testAll(3, 6);
        }

        // Without a source size, the bitmap itself is the source.
        private function testAll(sourceWidth:int = 0, sourceHeight:int = 0):void {
            trace("from " + (sourceWidth ? "another " + sourceWidth + "x" + sourceHeight : "itself"));
            for each (var copySource:Boolean in [false, true]) {
                for each (var operation:String in ["<", "<=", ">", ">=", "==", "!="]) {
                    for (var y:int = -1; y <= 1; y++) {
                        for (var x:int = -1; x <= 1; x++) {
                            var bitmap:BitmapData = createBitmap(4, 4, 7);
                            var source:BitmapData = sourceWidth ? createBitmap(sourceWidth, sourceHeight, 11) : bitmap;
                            test(bitmap, source, operation, new Point(x, y), copySource);
                        }
                    }
                }
            }
        }

        private function test(bitmap:BitmapData, source:BitmapData, operation:String, point:Point, copySource:Boolean):void {
            // Rendering the bitmap before the call as well means that afterwards,
            // only the pixels that changed have to be updated in the renderer.
            render(bitmap);

            var rect:Rectangle = new Rectangle(0, 0, source.width - 1, source.height - 1);
            var count:uint = bitmap.threshold(source, rect, point, operation, 12, 0xFF00001A, 0xFF, copySource);

            var pixels:String = dump(bitmap);
            var rendered:String = dump(render(bitmap));
            trace("  " + operation + " m to " + point.x + "," + point.y + (copySource ? " with copySource" : "") + ": " + count + " " + pixels + (rendered == pixels ? "" : " rendered as " + rendered));
        }

        private function createBitmap(width:int, height:int, step:int):BitmapData {
            var bitmap:BitmapData = new BitmapData(width, height, true, 0);
            for (var i:int = 0; i < width * height; i++) {
                bitmap.setPixel32(i % width, i / width, 0xFF000000 | (i * step % 26));
            }
            return bitmap;
        }

        private function render(bitmap:BitmapData):BitmapData {
            var target:BitmapData = new BitmapData(bitmap.width, bitmap.height, true, 0);
            target.draw(new Bitmap(bitmap));
            return target;
        }

        // Each pixel is shown as a letter, and those that were set as a #.
        private function dump(bitmap:BitmapData):String {
            var rows:Array = [];
            for (var y:int = 0; y < bitmap.height; y++) {
                var row:String = "";
                for (var x:int = 0; x < bitmap.width; x++) {
                    row += "abcdefghijklmnopqrstuvwxyz#".charAt(bitmap.getPixel(x, y));
                }
                rows.push(row);
            }
            return rows.join(" ");
        }
    }
}
