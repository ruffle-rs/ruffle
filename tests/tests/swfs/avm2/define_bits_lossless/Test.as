package {
    import flash.display.BitmapData;
    import flash.display.MovieClip;
    import flash.utils.getQualifiedClassName;

    public class Test extends MovieClip {
        public function Test() {
            // Each pixel is printed as alpha, red, green and blue.
            var classes:Array = [
                Rgb32, ColorMap8Width1, ColorMap8Width2, ColorMap8Width3, ColorMap8Width4,
                Rgb15Width2, Rgb15Width3, Rgb15Levels,
                Rgb32Alpha, ColorMap8Alpha, Rgb15Alpha, Rgb32TooLong
            ];

            for each (var bitmapClass:Class in classes) {
                var bitmap:BitmapData = new bitmapClass();
                trace(getQualifiedClassName(bitmap) + ", " + bitmap.width + "x" + bitmap.height);
                for (var y:int = 0; y < bitmap.height; y++) {
                    var pixels:Array = [];
                    for (var x:int = 0; x < bitmap.width; x++) {
                        var argb:uint = bitmap.getPixel32(x, y);
                        pixels.push([argb >>> 24, argb >> 16 & 255, argb >> 8 & 255, argb & 255].join(" "));
                    }
                    trace("  row " + y + ": " + pixels.join(", "));
                }
            }
        }
    }
}
