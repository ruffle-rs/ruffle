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

function test(label, alphaPoint) {
    var source = new BitmapData(2, 2, false, 0xFF0000);
    var dest = createDest(true);
    dest.copyPixels(source, rect, origin, alpha, alphaPoint, false);
    dump(label, dest);
}

test("(0, 0)", new Point(0, 0));
test("(1, 0)", new Point(1, 0));
test("(0, 1)", new Point(0, 1));
test("(1, 1)", new Point(1, 1));

test("only x", {x: 1});
test("only y", {y: 1});

test("NaN", {x: NaN, y: NaN});
test("null", {x: null, y: null});
test("non-numeric strings", {x: "abc", y: "abc"});

var inherited = {};
inherited.__proto__ = {x: 1, y: 1};
test("inherited", inherited);

var getters = {};
getters.addProperty("x", function() {
    trace("get x");
    return 1;
}, null);
getters.addProperty("y", function() {
    trace("get y");
    return 1;
}, null);
test("getters", getters);
