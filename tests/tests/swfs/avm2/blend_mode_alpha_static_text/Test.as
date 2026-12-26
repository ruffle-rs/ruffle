package {
    import flash.display.BitmapData;
    import flash.display.BlendMode;
    import flash.display.DisplayObject;
    import flash.display.Sprite;

    // A static text with a blend mode isn't drawn as a group: its alpha applies
    // to each glyph, and the one below shows through the one above.
    //
    // The SWF has the text on the root's timeline (DefineFont, DefineText and
    // PlaceObject2 tags): two glyphs that are 4x4 pixel squares, the first at 0
    // in 0x800000 and the second at 2 pixels in 0x000080.
    // Each line has two pixels, as alpha, red, green and blue.
    public class Test extends Sprite {
        public function Test() {
            var text:DisplayObject = getChildAt(0);
            for each (var mode:String in [BlendMode.NORMAL, BlendMode.LAYER, BlendMode.MULTIPLY]) {
                text.blendMode = mode;
                text.alpha = 0.5;
                var result:BitmapData = new BitmapData(6, 2, true, 0);
                result.draw(this);
                trace(mode + ": " + pixel(result, 1) + ", overlap: " + pixel(result, 3));
            }
        }
        private function pixel(data:BitmapData, x:int):String {
            var color:uint = data.getPixel32(x, 1);
            return (color >>> 24) + " " + ((color >>> 16) & 0xFF) + " " + ((color >>> 8) & 0xFF) + " " + (color & 0xFF);
        }
    }
}
