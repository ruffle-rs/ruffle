package {
	import flash.display.Sprite;

	public class Test extends Sprite {
		public function Test() {
			run();
		}
	}
}

import flash.display.BitmapData;
import flash.display.Sprite;
import flash.geom.Matrix;
import flash.geom.Rectangle;

// Which pixels along a line were drawn on at all: how opaque depends on the renderer's
// antialiasing, whether anything is there does not.
function touched(bitmap:BitmapData, alongX:Boolean):String {
	var marks:String = "";
	var length:int = alongX ? bitmap.width : bitmap.height;
	for (var i:int = 0; i < length; i++) {
		var pixel:uint = alongX
			? bitmap.getPixel32(i, bitmap.height >> 1)
			: bitmap.getPixel32(bitmap.width >> 1, i);
		marks += (pixel >>> 24) > 0 ? "#" : ".";
	}
	return marks;
}

// Draw the box at a size, its bounds against the bitmap's top left corner, into a bitmap
// just big enough for them.
function draw(box:Sprite, scaleX:Number, scaleY:Number):void {
	var bounds:Rectangle = box.getBounds(box);
	var matrix:Matrix = new Matrix();
	matrix.translate(-bounds.x, -bounds.y);
	matrix.scale(scaleX, scaleY);
	var bitmap:BitmapData = new BitmapData(
		Math.round(bounds.width * scaleX + 0.5),
		Math.round(bounds.height * scaleY + 0.5),
		true, 0);
	bitmap.draw(box, matrix);
	trace("scaled by " + scaleX + ", " + scaleY + " into " + bitmap.width + "x" + bitmap.height);
	trace("  down the middle:   " + touched(bitmap, false));
	trace("  across the middle: " + touched(bitmap, true));
}

function run():void {
	var box:Sprite = new Box();
	// squashed more on one axis than the other
	draw(box, 0.11328125, 0.0653076171875);
	draw(box, 0.0653076171875, 0.11328125);
	draw(box, 0.02, 0.1);
	draw(box, 0.1, 0.02);
	// and the same on both
	draw(box, 0.05, 0.05);
	draw(box, 0.1, 0.1);
}
