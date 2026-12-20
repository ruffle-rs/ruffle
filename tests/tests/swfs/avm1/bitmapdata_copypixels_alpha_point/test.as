var BitmapData = flash.display.BitmapData;
var Point = flash.geom.Point;
var Rectangle = flash.geom.Rectangle;

var rect = new Rectangle(0, 0, 2, 2);
var origin = new Point(0, 0);

var alpha = new BitmapData(3, 3, true, 0x00000000);
alpha.setPixel32(0, 0, 0xFF000000);
alpha.setPixel32(2, 0, 0xFF000000);
alpha.setPixel32(2, 1, 0xFF000000);
alpha.setPixel32(0, 2, 0xFF000000);
alpha.setPixel32(1, 2, 0xFF000000);

function createDest(transparent) {
    return new BitmapData(2, 2, transparent, 0xFF0000FF);
}

function hex(color) {
    var result = "";
    for (var shift = 28; shift >= 0; shift -= 4) {
        result += ((color >> shift) & 0xF).toString(16);
    }
    return result;
}

function dump(label, bitmap) {
    trace(label);
    for (var y = 0; y < 2; y++) {
        trace("  " + hex(bitmap.getPixel32(0, y)) + " " + hex(bitmap.getPixel32(1, y)));
    }
}

function testArguments(destTransparent, sourceTransparent) {
    trace("dest transparent: " + destTransparent + ", source transparent: " + sourceTransparent);

    var source = new BitmapData(2, 2, sourceTransparent, 0xFFFF0000);
    source.setPixel32(0, 1, 0x00000000);
    source.setPixel32(1, 1, 0x80FFFFFF);

    var dest = createDest(destTransparent);
    dest.copyPixels(source, rect, origin);
    dump("no alphaBitmap", dest);

    dest = createDest(destTransparent);
    dest.copyPixels(source, rect, origin, alpha);
    dump("alphaPoint omitted", dest);

    if (!destTransparent) {
        dest = createDest(destTransparent);
        dest.copyPixels(source, rect, origin, alpha, undefined);
        dump("alphaPoint undefined", dest);

        dest = createDest(destTransparent);
        dest.copyPixels(source, rect, origin, alpha, null);
        dump("alphaPoint null", dest);
    }

    dest = createDest(destTransparent);
    dest.copyPixels(source, rect, origin, alpha, undefined, false);
    dump("alphaPoint undefined, mergeAlpha false", dest);

    dest = createDest(destTransparent);
    dest.copyPixels(source, rect, origin, alpha, undefined, true);
    dump("alphaPoint undefined, mergeAlpha true", dest);

    dest = createDest(destTransparent);
    dest.copyPixels(source, rect, origin, alpha, null, false);
    dump("alphaPoint null, mergeAlpha false", dest);

    dest = createDest(destTransparent);
    dest.copyPixels(source, rect, origin, alpha, null, true);
    dump("alphaPoint null, mergeAlpha true", dest);

    dest = createDest(destTransparent);
    dest.copyPixels(source, rect, origin, alpha, origin, false);
    dump("alphaPoint (0, 0), mergeAlpha false", dest);

    trace("");
}

function testCoercion(label, alphaPoint) {
    var source = new BitmapData(2, 2, false, 0xFF0000);
    var dest = createDest(true);
    try {
        trace("result: " + dest.copyPixels(source, rect, origin, alpha, alphaPoint, false));
    } catch (e) {
        trace("caught: " + e);
    }
    dump(label, dest);
}

function returning(name, value) {
    return {valueOf: function() {
        trace(name + ".valueOf");
        return value;
    }};
}

function throwing(name) {
    return {valueOf: function() {
        trace(name + ".valueOf");
        throw "error from " + name;
    }};
}

testArguments(true, true);
testArguments(true, false);
testArguments(false, true);
testArguments(false, false);

testCoercion("(1, 1)", new Point(1, 1));
testCoercion("strings", {x: "1", y: "1"});
testCoercion("fractions", {x: 1.9, y: 1.9});
testCoercion("booleans", {x: true, y: true});
testCoercion("zero", {x: 0, y: 0});
testCoercion("negative zero", {x: -0, y: -0});
testCoercion("valueOf", {x: returning("x", 1), y: returning("y", 1)});
testCoercion("x throws", {x: throwing("x"), y: returning("y", 1)});
testCoercion("y throws", {x: returning("x", 1), y: throwing("y")});
