import flash.display.BitmapData;

trace("Equivalent");
var b1 = new BitmapData(1, 1, true, 0xFFAABBCC);
var b2 = new BitmapData(1, 1, true, 0xFFAABBCC);
trace(b1.compare(b2));
trace("");

trace("First disposed");
var b1 = new BitmapData(1, 1, true, 0xFFAABBCC);
b1.dispose();
var b2 = new BitmapData(1, 1, true, 0xFFAABBCC);
trace(b1.compare(b2));
trace("");

trace("Second disposed");
var b1 = new BitmapData(1, 1, true, 0xFFAABBCC);
var b2 = new BitmapData(1, 1, true, 0xFFAABBCC);
b2.dispose();
trace(b1.compare(b2));
trace("");

trace("Both disposed");
var b1 = new BitmapData(1, 1, true, 0xFFAABBCC);
b1.dispose();
var b2 = new BitmapData(1, 1, true, 0xFFAABBCC);
b2.dispose();
trace(b1.compare(b2));
trace("");

trace("Different widths");
var b1 = new BitmapData(1, 1, true, 0xFFAABBCC);
var b2 = new BitmapData(2, 1, true, 0xFFAABBCC);
trace(b1.compare(b2));
trace("");

trace("Different heights");
var b1 = new BitmapData(1, 1, true, 0xFFAABBCC);
var b2 = new BitmapData(1, 2, true, 0xFFAABBCC);
trace(b1.compare(b2));
trace("");

trace("Different widths and heights");
var b1 = new BitmapData(1, 1, true, 0xFFAABBCC);
var b2 = new BitmapData(2, 2, true, 0xFFAABBCC);
trace(b1.compare(b2));
trace("");

trace("Invalid parameter");
var b1 = new BitmapData(1, 1, true, 0xFFAABBCC);
trace(b1.compare("invalid"));
trace("");

trace("Invalid this");
var b1 = new BitmapData(1, 1, true, 0xFFAABBCC);
trace(BitmapData.prototype.compare.call("invalid", b1));
trace("");

trace("Invalid this and parameter");
trace(BitmapData.prototype.compare.call("invalid", "invalid"));
trace("");

trace("Different pixels");
var b1 = new BitmapData(3, 3, true);
b1.setPixel32(0, 0, 0xFFAABBCC);
b1.setPixel32(0, 1, 0x00AAAAAA);
b1.setPixel32(0, 2, 0xFFAABBCC);
b1.setPixel32(1, 0, 0xFFDDEEFF);
b1.setPixel32(1, 1, 0xFFAABBCC);
b1.setPixel32(1, 2, 0xFEAABBCC);
b1.setPixel32(2, 0, 0xFFAABBCC);
// b1.setPixel32(2, 1, 0);
// b1.setPixel32(2, 2, 0);
var b2 = new BitmapData(3, 3, true);
b2.setPixel32(0, 0, 0xFFAABBCC);
b2.setPixel32(0, 1, 0x00BBBBBB);
b2.setPixel32(0, 2, 0xFFDDEEFF);
b2.setPixel32(1, 0, 0xFFAABBCC);
b2.setPixel32(1, 1, 0xFEAABBCC);
b2.setPixel32(1, 2, 0xFFAABBCC);
b2.setPixel32(2, 0, 0xFEDDEEFF);
// b2.setPixel32(2, 1, 0);
// b2.setPixel32(2, 2, 0);
var c = b1.compare(b2);
for (var i = 0; i < c.width; i++) {
	for (var j = 0; j < c.height; j++) {
		trace("(" + i + ", " + j + "): " + c.getPixel32(i, j));
	}
}
trace("");
