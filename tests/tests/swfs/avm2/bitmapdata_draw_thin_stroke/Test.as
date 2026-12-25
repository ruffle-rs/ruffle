package {
    import flash.display.BitmapData;
    import flash.display.CapsStyle;
    import flash.display.DisplayObject;
    import flash.display.LineScaleMode;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.geom.Matrix;

    // Strokes are never drawn thinner than a pixel, even if their bounds are thinner.
    public class Test extends Sprite {
        public function Test() {
            // The bounds of a line with a thickness of 0 are empty.
            for each (var y:Number in [10, 10.5]) {
                testLine(0, y);
            }

            // Strokes that are much thinner than a pixel when they're scaled down.
            for each (var scale:Number in [0.1, 0.04]) {
                for each (var position:Number in [5.1, 5.25, 5.5]) {
                    testBox(scale, position);
                }
            }

            // The bounds are at the limits of Twips here, and extending them must not overflow.
            draw(new Box(), new Matrix(1, 0, 0, 1, -Infinity, -Infinity));
            trace("done");
        }

        private function testLine(thickness:Number, position:Number):void {
            trace("line of thickness " + thickness + " at " + position);

            var line:Shape = new Shape();
            line.graphics.lineStyle(thickness, 0, 1, false, LineScaleMode.NORMAL, CapsStyle.NONE);
            line.graphics.moveTo(5, position);
            line.graphics.lineTo(15, position);
            var bitmap:BitmapData = draw(line, null);
            trace("  horizontal: height " + line.height + ", " + column(bitmap, 0, 20));

            line.graphics.clear();
            line.graphics.lineStyle(thickness, 0, 1, false, LineScaleMode.NORMAL, CapsStyle.NONE);
            line.graphics.moveTo(position, 5);
            line.graphics.lineTo(position, 15);
            bitmap = draw(line, null);
            trace("  vertical: width " + line.width + ", " + row(bitmap, 0, 20));
        }

        private function testBox(scale:Number, position:Number):void {
            trace("box scaled by " + scale + " at " + position);

            var bitmap:BitmapData = draw(new Box(), new Matrix(scale, 0, 0, scale, position, position));
            var middle:int = position + 50 * scale;
            trace("  top: " + column(bitmap, 0, middle));
            trace("  bottom: " + column(bitmap, middle, 20));
            trace("  left: " + row(bitmap, 0, middle));
            trace("  right: " + row(bitmap, middle, 20));
        }

        private function draw(object:DisplayObject, matrix:Matrix):BitmapData {
            var bitmap:BitmapData = new BitmapData(20, 20, true, 0);
            bitmap.draw(object, matrix);
            return bitmap;
        }

        // The sum of all pixels across a stroke shows how thick it is and that no part of it is
        // missing, no matter which pixels it's spread over by the antialiasing.
        private function column(bitmap:BitmapData, from:int, to:int):String {
            var sum:uint = 0;
            for (var y:int = from; y < to; y++) {
                sum += bitmap.getPixel32(7, y) >>> 24;
            }
            return "alpha " + sum;
        }

        private function row(bitmap:BitmapData, from:int, to:int):String {
            var sum:uint = 0;
            for (var x:int = from; x < to; x++) {
                sum += bitmap.getPixel32(x, 7) >>> 24;
            }
            return "alpha " + sum;
        }
    }
}
