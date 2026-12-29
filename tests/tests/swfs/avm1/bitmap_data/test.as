import flash.display.BitmapData

function dumpBitmap(bitmap) {
	for(var x = 0; x < bitmap.width; x++) {
		for(var y = 0; y < bitmap.height; y++) {
			trace("// src.getPixel32(" + x + ", " + y + ")");
			trace(src.getPixel32(x, y));
		}
	}
}

var bitmap = new BitmapData(10.5, 10.5, false, 0xffffffff);
trace("// bitmap");
trace(bitmap);
trace("// bitmap.width");
trace(bitmap.width);
trace("// bitmap.height");
trace(bitmap.height);
trace("// bitmap.rectangle");
trace(bitmap.rectangle.toString());
trace("// bitmap.transparent");
trace(bitmap.transparent);

trace("// bitmap.width (after set to 100)");
bitmap.width = 100;
trace(bitmap.width);
trace("// bitmap.height (after set to 100)");
bitmap.height = 100;
trace(bitmap.height);

var no_args = new BitmapData();
trace("// no_args");
trace(no_args);
trace("// no_args.width");
trace(no_args.width);
trace("// no_args.height");
trace(no_args.height);


var big_bitmap = new BitmapData(99999, 99999, false, 0xffffffff);
trace("// big_bitmap");
trace(big_bitmap);
trace("// big_bitmap.width");
trace(big_bitmap.width);
trace("// big_bitmap.height");
trace(big_bitmap.height);


// Tests for get/setPixel(32)

trace("// get/set pixel with transparent = true");
var bitmap = new BitmapData(3, 3, true, 0xffffffff);
bitmap.setPixel32(0, 0, 0xffffffff);
trace("// getPixel32(0, 0) after setPixel32(0, 0, 0xffffffff)");
trace(bitmap.getPixel32(0, 0));
trace("// getPixel(0, 0)");
trace(bitmap.getPixel(0, 0));

bitmap.setPixel32(0, 0, 0x80ffffff);
trace("// getPixel32(0, 0) after setPixel32(0, 0, 0x80ffffff)");
trace(bitmap.getPixel32(0, 0));
trace("// getPixel(0, 0)");
trace(bitmap.getPixel(0, 0));

bitmap.setPixel(0, 0, 0xBBBBBB);
trace("// getPixel32(0, 0) after setPixel(0, 0, 0xBBBBBB)");
trace(bitmap.getPixel32(0, 0));
trace("// getPixel(0, 0)");
trace(bitmap.getPixel(0, 0));

bitmap.setPixel32(0, 0, 0x00ffffff);
trace("// getPixel32(0, 0) after setPixel32(0, 0, 0x00ffffff)");
trace(bitmap.getPixel32(0, 0));
trace("// getPixel(0, 0)");
trace(bitmap.getPixel(0, 0));

trace("// get/set pixel with transparent = false");
var bitmap = new BitmapData(3, 3, false, 0xffffffff);
bitmap.setPixel32(0, 0, 0xffffffff);
trace("// getPixel32(0, 0) after setPixel32(0, 0, 0xffffffff)");
trace(bitmap.getPixel32(0, 0));
trace("// getPixel(0, 0)");
trace(bitmap.getPixel(0, 0));

bitmap.setPixel32(0, 0, 0x80ffffff);
trace("// getPixel32(0, 0) after setPixel32(0, 0, 0x80ffffff)");
trace(bitmap.getPixel32(0, 0));
trace("// getPixel(0, 0)");
trace(bitmap.getPixel(0, 0));

bitmap.setPixel(0, 0, 0xBBBBBB);
trace("// getPixel32(0, 0) after setPixel(0, 0, 0xBBBBBB)");
trace(bitmap.getPixel32(0, 0));
trace("// getPixel(0, 0)");
trace(bitmap.getPixel(0, 0));

bitmap.setPixel32(0, 0, 0x00ffffff);
trace("// getPixel32(0, 0) after setPixel32(0, 0, 0x00ffffff)");
trace(bitmap.getPixel32(0, 0));
trace("// getPixel(0, 0)");
trace(bitmap.getPixel(0, 0));


var bitmap_clone = bitmap.clone();
trace("// bitmap_clone");
trace(bitmap_clone);
trace("// bitmap_clone == bitmap");
trace(bitmap_clone == bitmap);

var clone2 = flash.filters.BitmapFilter.prototype.clone.apply(bitmap);
trace("// clone using bitmap filter");
trace(clone2);

trace("// clone a none bitmap data object");
var obj = new Object();
var clone_obj = BitmapData.prototype.clone.apply(obj);
trace("// clone_obj");
trace(clone_obj);



// Test copyChannel
var src = new BitmapData(2, 2, true, 0xFFFFFFFF);
var dest = new BitmapData(2, 2, true, 0xFFFFFFFF);
var pnt = new flash.geom.Point(0, 0);

src.setPixel32(0, 0, 0xFFFF0000);
src.setPixel32(1, 0, 0xFF00FF00);
src.setPixel32(0, 1, 0xFF0000FF);
src.setPixel32(1, 1, 0x12121212);

//TODO: try other rectangles, channels (multi too) and points
trace("// dest.copyChannel(src, src.rectangle, pnt, 1, 1)");
dest.copyChannel(src, src.rectangle, pnt, 1, 1);
dumpBitmap(dest);
dest.dispose();

// Test fillRect
var src = new BitmapData(2, 2, true, 0xFFFFFFFF);
trace("// fillRect(src.rectangle, 0xFF121212");
src.fillRect(src.rectangle, 0xFF121212);
dumpBitmap(src);
src.dispose();

var src = new BitmapData(2, 2, true, 0xFFFFFFFF);
trace("// fillRect(src.rectangle, 0xFF121212");
src.fillRect(src.rectangle, 0xFF121212);
dumpBitmap(src);
src.dispose();

// Fake rectangle
var rect = {x: 1, y: 1, width: 1, height: 1};
trace("// fillRect({x: 1, y: 1, width: 1, height: 1}, 0xFF242424");
src.fillRect(src.rectangle, 0xFF242424);
dumpBitmap(src);

// no color
trace("// fillRect(src.rectangle");
src.fillRect(src.rectangle);
dumpBitmap(src);

// no rect
trace("// fillRect()");
src.fillRect();
dumpBitmap(src);

// undef rect
trace("// fillRect(undefined, 0xFF121212");
src.fillRect(undefined, 0xFF121212);
dumpBitmap(src);
src.dispose();

// Negative rect x/y
var rect = {x: -10, y: 1, width: 1, height: 1};
trace("// fillRect({x: -10, y: 1, width: 1, height: 1}, 0xF3243434");
src.fillRect(src.rectangle, 0xF3243434);
dumpBitmap(src);

// Overflow
var rect = {x: 0, y: 1, width: 100, height: 100};
trace("// fillRect({x: 0, y: 1, width: 100, height: 100}, 0xFF424242");
src.fillRect(src.rectangle, 0xFF424242);
dumpBitmap(src);

//var src = new BitmapData(2, 2, true, 0xFFFFFFFF);
//trace("// fillRect(src.rectangle, 0x0a323232");
//TODO: is this actually respecting the alpha?

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
for (var i = 0; i < 32; i++ ){
	var color = (i << 24) | 0x00FFFFFF;
	src.fillRect(src.rectangle, color);

	trace("// src.getPixel32(0, 0) alpha = " + i);
	trace(src.getPixel32(0, 0).toString(16));
}
src.dispose();


// Test dispose
var disposed = new BitmapData(1, 1, true, 0xFFFFFFFF);
disposed.dispose();
trace("// disposed.width");
trace(disposed.width);
trace("// disposed.height");
trace(disposed.height);
trace("// disposed.transparent");
trace(disposed.transparent);
trace("// disposed.rectangle");
trace(disposed.rectangle);

trace("// disposed.applyFilter()");
trace(disposed.applyFilter());
trace("// disposed.clone()");
trace(disposed.clone());
trace("// disposed.colorTransform()");
trace(disposed.colorTransform());
trace("// disposed.copyChannel()");
trace(disposed.copyChannel());
trace("// disposed.copyPixels()");
trace(disposed.copyPixels());
trace("// disposed.dispose()");
trace(disposed.dispose());
trace("// disposed.draw()");
trace(disposed.draw());
trace("// disposed.fillRect()");
trace(disposed.filleRect());
trace("// disposed.floodFill()");
trace(disposed.floodFill());
trace("// disposed.generateFilterRect()");
trace(disposed.generateFilterRect());
trace("// disposed.getColorBoundsRect()");
trace(disposed.getColorBoundsRect());
trace("// disposed.getPixel(0, 0)");
trace(disposed.getPixel(0, 0));
trace("// disposed.getPixel32(0, 0)");
trace(disposed.getPixel32(0, 0));
trace("// disposed.hitTest()");
trace(disposed.hitTest());
trace("// disposed.loadBitmap()");
trace(disposed.loadBitmap());
trace("// disposed.merge()");
trace(disposed.merge());
trace("// disposed.noise()");
trace(disposed.noise());
trace("// disposed.paletteMap()");
trace(disposed.paletteMap());
trace("// disposed.perlinNoise()");
trace(disposed.perlinNoise());
trace("// disposed.pixelDissolve()");
trace(disposed.pixelDissolve());
trace("// disposed.scroll()");
trace(disposed.scroll());
trace("// disposed.setPixel(0, 0, 0)");
trace(disposed.setPixel(0, 0, 0));
trace("// disposed.setPixel32(0, 0, 0)");
trace(disposed.setPixel32(0, 0, 0));
trace("// disposed.threshold()");
trace(disposed.threshold());


var flood_filled = new BitmapData(2, 2, true, 0xFFFFFFFF);
flood_filled.floodFill(0, 0, 0xFFABABAB);
dumpBitmap(flood_filled);

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// getPixel (noargs)");
trace(src.getPixel());
trace("// getPixel (missing arg)");
trace(src.getPixel(0));
trace("// getPixel (-1, -1)");
trace(src.getPixel(-1, -1));
trace("// getPixel (10, 10)");
trace(src.getPixel(10, 10));

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// setPixel32 (noargs)");
src.setPixel32();
trace("// getPixel32(0, 0)");
trace(src.getPixel32(0, 0));

trace("// setPixel32 (0)");
src.setPixel32(0);
trace("// getPixel32(0, 0)");
trace(src.getPixel32(0, 0));

trace("// setPixel32 (0, 0)");
src.setPixel32(0, 0);
trace("// getPixel32(0, 0)");
trace(src.getPixel32(0, 0));

trace("// setPixel32 (-1, -1, 0xFFFF00FF)");
src.setPixel32(-1, -1, 0xFFFF00FF);
trace("// getPixel32(0, 0)");
trace(src.getPixel32(0, 0));

trace("// setPixel32 (0, 0, 0xFF00FF00)");
src.setPixel32(0, 0, 0xFF00FF00);
trace("// getPixel32(0, 0)");
trace(src.getPixel32(0, 0));

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// setPixel (noargs)");
src.setPixel();
trace("// getPixel32(0, 0)");
trace(src.getPixel32(0, 0));

trace("// setPixel (0)");
src.setPixel(0);
trace("// getPixel32(0, 0)");
trace(src.getPixel32(0, 0));

trace("// setPixel (0, 0)");
src.setPixel(0, 0);
trace("// getPixel32(0, 0)");
trace(src.getPixel32(0, 0));

trace("// setPixel (0, 0, 0xFF00FF00)");
src.setPixel(0, 0, 0xFF00FF00);
trace("// getPixel32(0, 0)");
trace(src.getPixel32(0, 0));

trace("// setPixel (-1, -1, 0xFFFF00FF)");
src.setPixel(-1, -1, 0xFFFF00FF);
trace("// getPixel32(0, 0)");
trace(src.getPixel32(0, 0));


var scrol = new BitmapData(5, 5, true, 0xFFFFFFFF);
scrol.setPixel32(2, 2, 0xFF00FF00);
dumpBitmap(scrol);
scrol.scroll(1, 0);
dumpBitmap(scrol);
scrol.scroll(0, 1);
dumpBitmap(scrol);
scrol.scroll(1, 1);
dumpBitmap(scrol);
scrol.scroll(-1, 0);
dumpBitmap(scrol);
scrol.scroll(0, -1);
dumpBitmap(scrol);
scrol.scroll(-1, -1);
dumpBitmap(scrol);
scrol.scroll(0, 0);
dumpBitmap(scrol);
scrol.setPixel32(4, 4, 0xFF00FF00);
scrol.scroll(100, 100);
dumpBitmap(scrol);
scrol.setPixel32(4, 4, 0xFF00FF00);
scrol.scroll(-100, -100);
dumpBitmap(scrol);

// Invalid floodFill
var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// floodFill (noargs)");
src.floodFill();
dumpBitmap(src);
trace("// floodFill (0)");
src.floodFill(0);
dumpBitmap(src);
trace("// floodFill (0, 0)");
src.floodFill(0, 0);
dumpBitmap(src);
trace("// floodFill (-1, -1, 0xFFFF00FF)");
src.floodFill(-1, -1, 0xFFFF00FF);
dumpBitmap(src);
trace("// floodFill (0, 0, 0xFF00FF00)");
src.floodFill(0, 0, 0xFF00FF00);
dumpBitmap(src);

// Invalid noise
var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// noise (noargs)");
src.noise();
dumpBitmap(src);

trace("// noise with channelOptions 1|4");
src.noise(0, 1, 255, 1|4, false);
var x = src.getPixel32(0, 0);
var b = x & 0xFF;
var g = (x >> 8) & 0xff;
var r = (x >> 16) & 0xff;
var a = (x >> 24) & 0xff;
trace("a: " + (a!=255) + ", r: " + (r>0) + ", g:" + (g>0) + ", b:" +(b>0));

trace("// noise with channelOptions 2");
src.noise(0, 1, 255, 2, false);
var x = src.getPixel32(0, 0);
var b = x & 0xFF;
var g = (x >> 8) & 0xff;
var r = (x >> 16) & 0xff;
var a = (x >> 24) & 0xff;
trace("a: " + (a!=255) + ", r: " + (r>0) + ", g:" + (g>0) + ", b:" +(b>0));

trace("// noise with channelOptions 8");
src.noise(0, 1, 255, 8, false);
var x = src.getPixel32(0, 0);
var b = x & 0xFF;
var g = (x >> 8) & 0xff;
var r = (x >> 16) & 0xff;
var a = (x >> 24) & 0xff;
trace("a: " + (a!=255) + ", r: " + (r>0) + ", g:" + (g>0) + ", b:" + (b>0));

trace("// noise with channelOptions 8, grayScale true");
src.noise(0, 1, 255, 8, true);
var x = src.getPixel32(0, 0);
var b = x & 0xFF;
var g = (x >> 8) & 0xff;
var r = (x >> 16) & 0xff;
var a = (x >> 24) & 0xff;
trace("a: " + (a!=255) + ", r: " + (r>0) + ", g:" + (g>0) + ", b:" + (b>0));

trace("// noise with channelOptions 1, grayScale true");
src.noise(0, 1, 255, 1, true);
var x = src.getPixel32(0, 0);
var b = x & 0xFF;
var g = (x >> 8) & 0xff;
var r = (x >> 16) & 0xff;
var a = (x >> 24) & 0xff;
trace("a: " + (a!=255) + ", r: " + (r>0) + ", g:" + (g>0) + ", b:" + (b>0));

// ColorTransform
var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// src.colorTransform(src.rectangle, ColorTransform(0, 0, 0, 0, 0, 0, 0, 0))");
src.colorTransform(src.rectangle, new flash.geom.ColorTransform(0, 0, 0, 0, 0, 0, 0, 0));
dumpBitmap(src);

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// src.colorTransform(src.rectangle, ColorTransform(0.5, 0.5, 0.5, 0.5, 0, 0, 0, 0))");
src.colorTransform(src.rectangle, new flash.geom.ColorTransform(0.5, 0.5, 0.5, 0.5, 0, 0, 0, 0));
var x = src.getPixel32(0, 0);
var b = x & 0xFF;
var g = (x >> 8) & 0xff;
var r = (x >> 16) & 0xff;
var a = (x >> 24) & 0xff;
trace("a: " + a + ", r: " + r + ", g:" + g + ", b:" + b);
dumpBitmap(src);

var src = new BitmapData(1, 1, true, 0xFF000000);
trace("// src.colorTransform(src.rectangle, ColorTransform(0, 0, 0, 0, 32, 32, 32, 32))");
src.colorTransform(src.rectangle, new flash.geom.ColorTransform(0, 0, 0, 0, 32, 32, 32, 32));
var x = src.getPixel32(0, 0);
var b = x & 0xFF;
var g = (x >> 8) & 0xff;
var r = (x >> 16) & 0xff;
var a = (x >> 24) & 0xff;
trace("a: " + a + ", r: " + r + ", g:" + g + ", b:" + b);
dumpBitmap(src);


var src = new BitmapData(2, 2, true, 0xFFFFFFFF);
trace("// src.colorTransform({x: -1, y: -1, width: 1, height: 1}, ColorTransform(0, 0, 0, 0, 0, 0, 0, 0))");
src.colorTransform({x: -1, y: -1, width: 1, height: 1}, new flash.geom.ColorTransform(0, 0, 0, 0, 0, 0, 0, 0));
dumpBitmap(src);

var src = new BitmapData(2, 2, true, 0xFFFFFFFF);
trace("// src.colorTransform({x: 0, y: 0, width: 3, height: 3}, ColorTransform(0, 0, 0, 0, 0, 0, 0, 0))");
src.colorTransform({x: 0, y: 0, width: 3, height: 3}, new flash.geom.ColorTransform(0, 0, 0, 0, 0, 0, 0, 0));
dumpBitmap(src);

var src = new BitmapData(2, 2, true, 0xFFFFFFFF);
trace("// src.colorTransform(src.rectangle)");
src.colorTransform({x: -1, y: -1, width: 1, height: 1});
dumpBitmap(src);

var src = new BitmapData(2, 2, true, 0xFFFFFFFF);
trace("// src.colorTransform(noargs)");
src.colorTransform();
dumpBitmap(src);

var src = new BitmapData(2, 2, true, 0xFFFFFFFF);
trace("// src.colorTransform({x: 0, y: 0, width: 2, height: 2}, ColorTransform(0, 0, 0, 0, 0, 0, 0, 0))");
src.colorTransform({x: 0, y: 0, width: 2, height: 2}, new flash.geom.ColorTransform(0, 0, 0, 0, 0, 0, 0, 0));
dumpBitmap(src);

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// src.colorTransform(src.rectangle, {redMultiplier: 1})");
src.colorTransform(src.rectangle, {redMultiplier: 1});
dumpBitmap(src);

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// src.colorTransform(src.rectangle, {greenMultiplier: 1})");
src.colorTransform(src.rectangle, {greenMultiplier: 1});
dumpBitmap(src);

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// src.colorTransform(src.rectangle, {blueMultiplier: 1})");
src.colorTransform(src.rectangle, {blueMultiplier: 1});
dumpBitmap(src);

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// src.colorTransform(src.rectangle, {alphaMultiplier: 1})");
src.colorTransform(src.rectangle, {alphaMultiplier: 1});
dumpBitmap(src);

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// src.colorTransform(src.rectangle, {redMultiplier: 0, greenMultiplier: 0, blueMultiplier: 0, alphaMultiplier: 0})");
src.colorTransform(src.rectangle, {redMultiplier: 0, greenMultiplier: 0, blueMultiplier: 0, alphaMultiplier: 0});
dumpBitmap(src);

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// src.colorTransform(src.rectangle, {redMultiplier: 0, greenMultiplier: 0, blueMultiplier: 0, alphaMultiplier: 0, redOffset: 0})");
src.colorTransform(src.rectangle, {redMultiplier: 0, greenMultiplier: 0, blueMultiplier: 0, alphaMultiplier: 0, redOffset: 0});
dumpBitmap(src);

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// src.colorTransform(src.rectangle, {redMultiplier: 0, greenMultiplier: 0, blueMultiplier: 0, alphaMultiplier: 0, redOffset: 0, greenOffset: 0})");
src.colorTransform(src.rectangle, {redMultiplier: 0, greenMultiplier: 0, blueMultiplier: 0, alphaMultiplier: 0, redOffset: 0, greenOffset: 0});
dumpBitmap(src);

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// src.colorTransform(src.rectangle, {redMultiplier: 0, greenMultiplier: 0, blueMultiplier: 0, alphaMultiplier: 0, redOffset: 0, greenOffset: 0, blueOffset: 0})");
src.colorTransform(src.rectangle, {redMultiplier: 0, greenMultiplier: 0, blueMultiplier: 0, alphaMultiplier: 0, redOffset: 0, greenOffset: 0, blueOffset: 0});
dumpBitmap(src);

var src = new BitmapData(1, 1, true, 0xFFFFFFFF);
trace("// src.colorTransform(src.rectangle, {redMultiplier: 0, greenMultiplier: 0, blueMultiplier: 0, alphaMultiplier: 0, redOffset: 0, greenOffset: 0, blueOffset: 0, alphaOffset: 0})");
src.colorTransform(src.rectangle, {redMultiplier: 0, greenMultiplier: 0, blueMultiplier: 0, alphaMultiplier: 0, redOffset: 0, greenOffset: 0, blueOffset: 0, alphaOffset: 0});
dumpBitmap(src);

// getColorBoundsRect
var src = new BitmapData(3, 3, true, 0xFFFFFFFF);
src.setPixel32(0, 0, 0xFF00FF00);
trace("// src.getColorBoundsRect(0xFFFFFFFF, 0xFFFFFFFF, true)");
trace(src.getColorBoundsRect(0xFFFFFFFF, 0xFFFFFFFF, true));
trace("// src.getColorBoundsRect(0xFFFFFFFF, 0xFFFFFFFF, false)");
trace(src.getColorBoundsRect(0xFFFFFFFF, 0xFFFFFFFF, false));
src.setPixel32(1, 1, 0xFF00FF00);
trace("// src.getColorBoundsRect(0xFFFFFFFF, 0xFFFFFFFF, true)");
trace(src.getColorBoundsRect(0xFFFFFFFF, 0xFFFFFFFF, true));
trace("// src.getColorBoundsRect(0xFFFFFFFF, 0xFFFFFFFF, false)");
trace(src.getColorBoundsRect(0xFFFFFFFF, 0xFFFFFFFF, false));
src.setPixel32(0, 0, 0xFFFFFFFF);
trace("// src.getColorBoundsRect(0xFFFFFFFF, 0xFFFFFFFF, true)");
trace(src.getColorBoundsRect(0xFFFFFFFF, 0xFFFFFFFF, true));
trace("// src.getColorBoundsRect(0xFFFFFFFF, 0xFFFFFFFF, false)");
trace(src.getColorBoundsRect(0xFFFFFFFF, 0xFFFFFFFF, false));
src.setPixel32(1, 1, 0x20000000);
trace("// src.getColorBoundsRect(0xFF000000, 0x00000000, false)");
trace(src.getColorBoundsRect(0xFF000000, 0x00000000, false));
trace("// src.getColorBoundsRect(0xFF000000, 0x00000000, true)");
trace(src.getColorBoundsRect(0xFF000000, 0x00000000, true));

// Invalid args
trace("// src.getColorBoundsRect() (noargs)");
trace(src.getColorBoundsRect());
trace("// src.getColorBoundsRect(0)");
trace(src.getColorBoundsRect(0));
trace("// src.getColorBoundsRect(0, 0)");
trace(src.getColorBoundsRect(0, 0));


// CopyChannel

var src = new BitmapData(2, 2, true, 0xFFFFFFFF);
src.setPixel32(0, 0, 0xFFFF0000);
src.setPixel32(1, 0, 0xFF00FF00);
src.setPixel32(0, 1, 0xFF0000FF);

trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 1, 1)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 1, 1);
dumpBitmap(dest);

trace("// dest.copyChannel(src, src.rectangle, Point(1, 1), 1, 1)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(1, 1), 1, 1);
dumpBitmap(dest);

trace("// dest.copyChannel(src, src.rectangle, Point(-1, -1), 1, 1)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(-1, -1), 1, 1);
dumpBitmap(dest);

trace("// dest.copyChannel(src, src.rectangle, {x: 0, y: 0}, 1, 1)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, {x: 0, y: 0}, 1, 1);
dumpBitmap(dest);

// 1 => 2,4,8

trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 1, 2)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 1, 2);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 1, 4)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 1, 4);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 1, 8)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 1, 8);
dumpBitmap(dest);

// 2 => 1,4,8,2

trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 2, 1)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 2, 1);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 2, 4)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 2, 4);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 2, 8)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 1, 8);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 2, 2)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 2, 2);
dumpBitmap(dest);

// 4 => 1,2,4,8

trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 4, 1)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 4, 1);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 4, 2)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 4, 2);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 4, 4)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 4, 4);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 4, 8)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 4, 8);
dumpBitmap(dest);

// 8 => 1,2,4,8

trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 8, 1)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 8, 1);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 8, 2)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 8, 2);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 8, 4)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 8, 4);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 8, 8)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 8, 8);
dumpBitmap(dest);


// Invalid args
var dest = new BitmapData(2, 2, true, 0xFF000000);
trace("// dest.copyChannel(no args)");
dest.copyChannel();
dumpBitmap(dest);
trace("// dest.copyChannel(src)");
dest.copyChannel(src);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle)");
dest.copyChannel(src, src.rectangle);
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0))");
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0));
dumpBitmap(dest);
trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 0)");
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 0);
dumpBitmap(dest);

trace("// dest.copyChannel(src, src.rectangle, Point(0, 0), 1, 1)");
var dest = new BitmapData(2, 2, true, 0xFF000000);
dest.copyChannel(src, src.rectangle, new flash.geom.Point(0, 0), 1, 1);
dumpBitmap(dest);
