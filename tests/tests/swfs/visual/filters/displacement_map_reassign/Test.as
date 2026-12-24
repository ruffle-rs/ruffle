package {
    import flash.display.BitmapData;
    import flash.display.BitmapDataChannel;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.filters.DisplacementMapFilter;
    import flash.filters.DisplacementMapFilterMode;
    import flash.geom.Point;
    import flash.geom.Rectangle;

    [SWF(width="300", height="120", frameRate="24")]
    public class Test extends Sprite {
        private static const SIZE:int = 80;

        private static const SCALE_X:Number = 80;

        // The maps only use these two colors: one for no shift, one for a
        // shift along X.
        private static const NO_SHIFT:uint = 0x808080;
        private static const SHIFT:uint = 0xFF0000;

        private var notReassigned:Sprite = createSquare(10);
        private var reassignedAtOnce:Sprite = createSquare(110);
        private var reassignedLater:Sprite = createSquare(210);

        private var notReassignedMap:BitmapData = createMap();
        private var reassignedAtOnceMap:BitmapData = createMap();
        private var reassignedLaterMap:BitmapData = createMap();

        private var frame:int = 0;

        public function Test() {
            assignFilter(notReassigned, notReassignedMap);
            assignFilter(reassignedAtOnce, reassignedAtOnceMap);
            assignFilter(reassignedLater, reassignedLaterMap);

            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function onEnterFrame(event:Event):void {
            frame++;

            // Let the squares be drawn with the original maps first.
            if (frame == 3) {
                changeMap(notReassignedMap);

                changeMap(reassignedAtOnceMap);
                assignFilter(reassignedAtOnce, reassignedAtOnceMap);

                changeMap(reassignedLaterMap);
            }

            if (frame == 4) {
                assignFilter(reassignedLater, reassignedLaterMap);

                removeEventListener(Event.ENTER_FRAME, onEnterFrame);
            }
        }

        // The left half is red, the right half is blue.
        private function createSquare(x:int):Sprite {
            var square:Sprite = new Sprite();

            square.graphics.beginFill(0xFF0000);
            square.graphics.drawRect(0, 0, SIZE / 2, SIZE);
            square.graphics.beginFill(0x0000FF);
            square.graphics.drawRect(SIZE / 2, 0, SIZE / 2, SIZE);
            square.graphics.endFill();

            square.x = x;
            square.y = 20;
            addChild(square);

            return square;
        }

        private function createMap():BitmapData {
            return new BitmapData(SIZE, SIZE, false, NO_SHIFT);
        }

        // Changes the top left quarter of the map.
        private function changeMap(map:BitmapData):void {
            map.fillRect(new Rectangle(0, 0, SIZE / 2, SIZE / 2), SHIFT);
        }

        private function assignFilter(square:Sprite, map:BitmapData):void {
            square.filters = [
                new DisplacementMapFilter(
                    map,
                    new Point(0, 0),
                    BitmapDataChannel.RED,
                    BitmapDataChannel.RED,
                    SCALE_X,
                    0,
                    DisplacementMapFilterMode.IGNORE
                )
            ];
        }
    }
}
