// Applies a DisplacementMapFilter whose mapBitmap has been disposed, and one
// created with an already disposed mapBitmap. Each clip is a blue square over
// a white stage. Polarity (#12300) does this; Ruffle used to panic in wgpu
// when creating a zero-sized texture for the disposed map.
import flash.display.BitmapData;
import flash.filters.DisplacementMapFilter;
import flash.geom.Point;

function makeClip(name, depth, x, color) {
  var mc = _root.createEmptyMovieClip(name, depth);
  mc.beginFill(color);
  mc.moveTo(0, 0);
  mc.lineTo(80, 0);
  mc.lineTo(80, 80);
  mc.lineTo(0, 80);
  mc.lineTo(0, 0);
  mc.endFill();
  mc._x = x;
  mc._y = 20;
  return mc;
}

var map = new BitmapData(40, 40, false, 0xff0000);
var filter = new DisplacementMapFilter(
  map, new Point(0, 0), 1, 2, 20, 20, "color", 0x00ff00, 1);

// Uses the map before it's disposed.
var before = makeClip("before", 1, 10, 0x0000ff);
before.filters = [filter];
trace("before dispose: filters=" + before.filters.length);
before.removeMovieClip();

map.dispose();
trace("after dispose: filter.mapBitmap=" + filter.mapBitmap
  + " width=" + filter.mapBitmap.width);

var after = makeClip("after", 2, 110, 0x0000ff);
after.filters = [filter];
trace("applied disposed: filters=" + after.filters.length);

var fresh = new DisplacementMapFilter(map, new Point(0, 0), 1, 2, 20, 20);
trace("fresh.mapBitmap=" + fresh.mapBitmap + " width=" + fresh.mapBitmap.width);

var third = makeClip("third", 3, 210, 0x0000ff);
third.filters = [fresh];
trace("third filters=" + third.filters.length);
