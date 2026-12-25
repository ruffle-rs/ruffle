import flash.display.BitmapData;
import flash.geom.Matrix;

// How far left and up of the stage the distant fills start, in stage pixels.
var DISTANCE = 100000;

// Texel size in stage pixels. It keeps texel edges at least 0.3 px away from pixel centers.
var TEXEL = 8.008;

var checkers = new BitmapData(256, 256, false, 0x3366CC);
for (var y = 0; y < 256; y++) {
    for (var x = y % 2; x < 256; x += 2) {
        checkers.setPixel(x, y, 0xF0C020);
    }
}

fill(5, DISTANCE, 100, new Matrix(TEXEL / 100, 0, 0, TEXEL / 100, 0, 0));
fill(50, DISTANCE, 400, new Matrix(TEXEL / 400, 0, 0, TEXEL / 400, 0, 0));
fill(95, DISTANCE, 100, new Matrix(-TEXEL / 100, 0, 0, TEXEL / 100, 0, 0));
fill(140, DISTANCE, 100, new Matrix(0, TEXEL / 100, -TEXEL / 100, 0, 0, 0));

// 4000 px is 80000 twips, and 16.16 fixed point stops at 32768.
fill(185, 0, 0.01, new Matrix(4000, 0, 0, 4000, 0, 0));

function fill(y, distance, scale, matrix) {
    var depth = _root.getNextHighestDepth();
    var clip = _root.createEmptyMovieClip("clip" + depth, depth);
    clip._x = -distance;
    clip._y = y - distance;
    clip._xscale = scale * 100;
    clip._yscale = scale * 100;

    var left = distance / scale;
    var top = distance / scale;
    var right = left + 200 / scale;
    var bottom = top + 40 / scale;

    clip.beginBitmapFill(checkers, matrix);
    clip.moveTo(left, top);
    clip.lineTo(right, top);
    clip.lineTo(right, bottom);
    clip.lineTo(left, bottom);
    clip.lineTo(left, top);
    clip.endFill();
}
