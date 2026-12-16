function rgbHex(n) {
	a = (n >> 24) & 0xFF;
	r = (n >> 16) & 0xFF;
	g = (n >> 8) & 0xFF;
	b = n & 0xFF;
	return a.toString(16) + ":" + r.toString(16) + ":" + g.toString(16) + ":" + b.toString(16);
}

function dumpBitmap(bitmap) {
	for(var x = 0; x < bitmap.width; x++) {
		for(var y = 0; y < bitmap.height; y++) {
			trace("// bitmap.getPixel32(" + x + ", " + y + ")");
			trace(rgbHex(bitmap.getPixel32(x, y)));
		}
	}
}

trace("// noise(1) without transparency");
var bd = new flash.display.BitmapData(1, 1, false, 0xFFFFFFFF);
bd.noise(1);
dumpBitmap(bd);

trace("// noise(2) without transparency");
var bd = new flash.display.BitmapData(1, 1, false, 0xFFFFFFFF);
bd.noise(2);
dumpBitmap(bd);


trace("// noise(1, 0, 255, 1, true) without transparency");
var bd = new flash.display.BitmapData(1, 10, false, 0xFFFFFFFF);
bd.noise(1, 0, 255, 1, true);
dumpBitmap(bd);

trace("// noise(1, 0, 255, 1, true) with transparency");
var bd = new flash.display.BitmapData(10, 1, true, 0xFFFFFFFF);
bd.noise(1, 0, 255, 1, true);
dumpBitmap(bd);

trace("// noise(1, 0, 255, 1, true) with transparency");
var bd = new flash.display.BitmapData(100, 1, true, 0xFFFFFFFF);
bd.noise(1, 0, 255, 1, true);
dumpBitmap(bd);

trace("// noise(0)");
var bd = new flash.display.BitmapData(3, 3, true);
bd.noise(0, 0, 255, 1, true);
dumpBitmap(bd);

trace("// noise(-1) without transparency");
var bd = new flash.display.BitmapData(3, 3, false);
bd.noise(-1, 0, 255, 1, true);
dumpBitmap(bd);

trace("// noise(2) (3x3)");
var bd = new flash.display.BitmapData(3, 3, true);
bd.noise(2);
dumpBitmap(bd);

trace("// noise(2) (6x6)");
var bd = new flash.display.BitmapData(6, 6, true);
bd.noise(2);
dumpBitmap(bd);

for (var i = 0; i < 20; i++){
	trace("// noise(" + i + ") (2x2)")
	var bd = new flash.display.BitmapData(2, 2, true);
	bd.noise(i);
	dumpBitmap(bd);
}

trace("// noise(1, 10, 11) (2x2)");
var bd = new flash.display.BitmapData(2, 2, true);
bd.noise(1, 10, 11);
dumpBitmap(bd);

trace("// noise(1, 10, 2) (2x2)");
var bd = new flash.display.BitmapData(2, 2, true);
bd.noise(1, 10, 2);
dumpBitmap(bd);

trace("// noise(1, 0, 255, 1) (2x2)");
var bd = new flash.display.BitmapData(2, 2, true);
bd.noise(1, 0, 255, 1);
dumpBitmap(bd);

trace("// noise(1, 0, 255, 1 | 2) (2x2)");
var bd = new flash.display.BitmapData(2, 2, true);
bd.noise(1, 0, 255, 1 | 2);
dumpBitmap(bd);

trace("// noise(1, 0, 255, 1 | 2 | 4) (2x2)");
var bd = new flash.display.BitmapData(2, 2, true);
bd.noise(1, 0, 255, 1 | 2 | 4);
dumpBitmap(bd);

trace("// noise(1, 0, 255, 1, true) (2x2)");
var bd = new flash.display.BitmapData(2, 2, true);
bd.noise(1, 0, 255, 1, true);
dumpBitmap(bd);

trace("// noise(1, 0, 255, 1 | 2, true) (2x2)");
var bd = new flash.display.BitmapData(2, 2, true);
bd.noise(1, 0, 255, 1 | 2, true);
dumpBitmap(bd);

trace("// noise(1, 0, 255, 1 | 2 | 4, true) (2x2)");
var bd = new flash.display.BitmapData(2, 2, true);
bd.noise(1, 0, 255, 1 | 2 | 4, true);
dumpBitmap(bd);
