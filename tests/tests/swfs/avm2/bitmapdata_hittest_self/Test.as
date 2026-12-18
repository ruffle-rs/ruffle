package {
	import flash.display.Bitmap;
	import flash.display.BitmapData;
	import flash.display.Shape;
	import flash.display.Sprite;
	import flash.geom.Point;
	import flash.geom.Rectangle;

	// draw() changes only one of the two compared areas, which is what made
	// hitTest panic when comparing a BitmapData with itself.
	public class Test extends Sprite {
		public function Test() {
			testWithBitmapData(new Point(0, 0), new Point(20, 0));
			testWithBitmapData(new Point(20, 0), new Point(0, 0));
			testWithBitmapData(new Point(0, 0), new Point(0, 0));
			testWithBitmapData(new Point(0, 0), new Point(25, 0));
			testWithBitmapData(new Point(0, 0), new Point(10, 0));
			testWithBitmapData(new Point(0, 0), new Point(30, 0));

			testWithBitmap(new Point(0, 0), new Point(20, 0));
			testWithBitmap(new Point(20, 0), new Point(0, 0));
			testWithBitmap(new Point(0, 0), new Point(30, 0));

			trace("// Done");
		}

		private function makeBitmapData():BitmapData {
			var bitmapData:BitmapData = new BitmapData(40, 10, true, 0);
			bitmapData.fillRect(new Rectangle(20, 0, 10, 10), 0xFF00FF00);

			var shape:Shape = new Shape();
			shape.graphics.beginFill(0xFF0000);
			shape.graphics.drawRect(0, 0, 10, 10);
			shape.graphics.endFill();
			bitmapData.draw(shape);

			return bitmapData;
		}

		private function testWithBitmapData(firstPoint:Point, secondPoint:Point):void {
			var bitmapData:BitmapData = makeBitmapData();
			var result:Boolean = bitmapData.hitTest(firstPoint, 1, bitmapData, secondPoint, 1);
			trace("BitmapData " + firstPoint + " " + secondPoint + ": " + result);
		}

		private function testWithBitmap(firstPoint:Point, secondPoint:Point):void {
			var bitmapData:BitmapData = makeBitmapData();
			var bitmap:Bitmap = new Bitmap(bitmapData);
			var result:Boolean = bitmapData.hitTest(firstPoint, 1, bitmap, secondPoint, 1);
			trace("Bitmap " + firstPoint + " " + secondPoint + ": " + result);
		}
	}
}
