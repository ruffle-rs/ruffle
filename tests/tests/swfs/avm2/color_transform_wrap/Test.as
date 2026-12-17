// Assigns ColorTransform objects with out-of-range, fractional and non-finite
// multipliers and offsets to transform.colorTransform, then reads them back.
// Also applies wrapped values with BitmapData.colorTransform and
// BitmapData.draw to a 1x1 bitmap and traces the resulting red channel.
package {
    import flash.display.BitmapData;
    import flash.display.Sprite;
    import flash.geom.ColorTransform;
    import flash.geom.Matrix;

    public class Test extends Sprite {
        public function Test() {
            var multipliers:Array = [
                1, 0.001, -0.001, -3.3, 127.99, 128, 200, 255, 256, 300, -128, -129,
                8388607.99, 8388608, -8388609, 1e10, -1e10, 1e300, NaN, Infinity, -Infinity
            ];
            for each (var m:Number in multipliers) {
                var mct:ColorTransform = new ColorTransform();
                mct.redMultiplier = m;
                trace("redMultiplier " + m + " -> " + roundTrip(mct).redMultiplier);
            }

            var offsets:Array = [
                10.7, -10.7, 255, 256, 32767, 32768, 40000, -32768, -32769, -40000, 65536, 65537,
                2147483647, 2147483647.5, 2147483648, 4294967301, -2147483649, 1e10, 1e300, NaN, Infinity, -Infinity
            ];
            for each (var o:Number in offsets) {
                var oct:ColorTransform = new ColorTransform();
                oct.redOffset = o;
                trace("redOffset " + o + " -> " + roundTrip(oct).redOffset);
            }

            trace("all " + roundTrip(new ColorTransform(200, -129, 300, 128.5, 40000, -40000, 65537, 32768)));

            var bitmapCases:Array = [
                [1, 40000], [1, 65537], [1, 2147483647.5], [257, 0], [-255, 0]
            ];
            for each (var c:Array in bitmapCases) {
                var multiplier:Number = c[0];
                var offset:Number = c[1];
                var bct:ColorTransform = new ColorTransform(multiplier, 1, 1, 1, offset, 0, 0, 0);
                trace("BitmapData colorTransform " + multiplier + " " + offset + " -> red " + bitmapRed(bct, false));
                trace("BitmapData draw " + multiplier + " " + offset + " -> red " + bitmapRed(bct, true));
            }
        }

        private function bitmapRed(ct:ColorTransform, draw:Boolean):uint {
            var bitmap:BitmapData = new BitmapData(1, 1, false, 0x808080);

            if (draw) {
                var source:BitmapData = new BitmapData(1, 1, false, 0x808080);
                bitmap.draw(source, new Matrix(), ct);
            } else {
                bitmap.colorTransform(bitmap.rect, ct);
            }

            return (bitmap.getPixel(0, 0) >> 16) & 0xFF;
        }

        private function roundTrip(ct:ColorTransform):ColorTransform {
            var sprite:Sprite = new Sprite();
            sprite.transform.colorTransform = ct;

            return sprite.transform.colorTransform;
        }
    }
}
