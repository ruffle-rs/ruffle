// Applies a DisplacementMapFilter whose mapBitmap has been disposed, and one
// created with an already disposed mapBitmap. Each clip is a blue square over
// a white stage. Polarity (#12300) does this in AVM1; Ruffle used to panic in
// wgpu when creating a zero-sized texture for the disposed map.
package {
    import flash.display.BitmapData;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.filters.DisplacementMapFilter;
    import flash.geom.Point;

    public class Test extends Sprite {
        public function Test() {
            var map:BitmapData = new BitmapData(40, 40, false, 0xff0000);
            var filter:DisplacementMapFilter = new DisplacementMapFilter(
                map, new Point(0, 0), 1, 2, 20, 20, "color", 0x00ff00, 1);

            // Uses the map before it's disposed.
            var before:Shape = makeShape(10);
            before.filters = [filter];
            trace("before dispose: filters=" + before.filters.length);
            removeChild(before);

            map.dispose();
            trace("after dispose: filter.mapBitmap=" + filter.mapBitmap);
            try {
                trace("width=" + filter.mapBitmap.width);
            } catch (e:Error) {
                trace("width: " + e.name + " " + e.errorID);
            }

            var after:Shape = makeShape(110);
            after.filters = [filter];
            trace("applied disposed: filters=" + after.filters.length);

            var fresh:DisplacementMapFilter = new DisplacementMapFilter(
                map, new Point(0, 0), 1, 2, 20, 20);
            trace("fresh.mapBitmap=" + fresh.mapBitmap);

            var third:Shape = makeShape(210);
            third.filters = [fresh];
            trace("third filters=" + third.filters.length);
        }

        private function makeShape(x:Number):Shape {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(0x0000ff);
            shape.graphics.drawRect(0, 0, 80, 80);
            shape.graphics.endFill();
            shape.x = x;
            shape.y = 20;
            addChild(shape);
            return shape;
        }
    }
}
