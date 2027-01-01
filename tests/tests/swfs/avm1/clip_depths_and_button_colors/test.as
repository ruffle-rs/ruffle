// Traces the color in the middle of every square. Squares are placed every 20
// pixels, and the background is white.
function dump(name) {
	trace("// " + name);
	var bitmap = new flash.display.BitmapData(60, 10, false, 0xFFFFFF);
	bitmap.draw(_root);
	for (var x = 5; x < 60; x += 20) {
		trace(x + ": " + bitmap.getPixel(x, 5).toString(16));
	}
	if (_root._currentframe == _root._totalframes) {
		_root.stop();
	}
}
