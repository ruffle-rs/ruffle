package {
    import flash.display.BitmapData;
    import flash.display.Sprite;
    import flash.geom.Point;

    public class Test extends Sprite {
        private static const COLORS:Array = [0xFFC86414, 0x80C86414, 0x014B9DE3];
        private static const ALPHAS:Array = [0, 64, 128, 200, 254, 255];

        public function Test() {
            for each (var sourceTransparent:Boolean in [true, false]) {
                for each (var targetTransparent:Boolean in [true, false]) {
                    for each (var mergeAlpha:Boolean in [false, true]) {
                        trace("source transparent: " + sourceTransparent
                            + ", target transparent: " + targetTransparent
                            + ", mergeAlpha: " + mergeAlpha);

                        for each (var color:uint in COLORS) {
                            testColor(color, sourceTransparent, targetTransparent, mergeAlpha);
                        }
                    }
                }
            }

            trace("Done");
        }

        private function testColor(
            color:uint,
            sourceTransparent:Boolean,
            targetTransparent:Boolean,
            mergeAlpha:Boolean
        ):void {
            var origin:Point = new Point(0, 0);
            var source:BitmapData = new BitmapData(1, 1, sourceTransparent, color);
            var results:Array = [];

            for each (var alpha:uint in ALPHAS) {
                var alphaBitmap:BitmapData = new BitmapData(1, 1, true, alpha << 24);
                var target:BitmapData = new BitmapData(1, 1, targetTransparent, 0x90305070);

                target.copyPixels(source, source.rect, origin, alphaBitmap, origin, mergeAlpha);
                results.push(target.getPixel32(0, 0).toString(16));
            }

            trace(color.toString(16) + ": " + results.join(" "));
        }
    }
}
