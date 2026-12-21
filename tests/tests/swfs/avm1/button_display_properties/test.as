// Tests the blendMode, filters, cacheAsBitmap and scale9Grid properties of
// Button.
//
// test.swf (from test.swfasm) places a Button with a 100x100 shape as `b`.
//
// Before assigning a tested value, each setter case first assigns a known
// value that differs from it, so that an ignored assignment can be told apart
// from one that sets the same value.

var F = flash.filters;
var blur = new F.BlurFilter(2, 3, 1);
var glow = new F.GlowFilter();
var shadow = new F.DropShadowFilter();
var G = flash.geom;

function filterName(f) {
    if (f instanceof F.BlurFilter) return "blur";
    if (f instanceof F.GlowFilter) return "glow";
    if (f instanceof F.DropShadowFilter) return "shadow";
    return typeof f;
}

function filtersToString(fs) {
    if (!(fs instanceof Array)) {
        return typeof fs;
    }
    var r = [];
    for (var i = 0; i < fs.length; i++) {
        r.push(filterName(fs[i]));
    }
    return "[" + r.join(",") + "]";
}

function rectToString(r) {
    if (typeof r != "object" || r == null) {
        return String(r);
    }
    var type = "Object";
    if (r instanceof G.Rectangle) {
        type = "Rectangle";
    }
    return type + "(" + r.x + "," + r.y + "," + r.width + "," + r.height + ")";
}

function state(o) {
    return "blendMode=" + o.blendMode +
        " filters=" + filtersToString(o.filters) +
        " cacheAsBitmap=" + o.cacheAsBitmap +
        " scale9Grid=" + rectToString(o.scale9Grid);
}

var noisy = {
    toString: function() {
        trace("  noisy.toString()");
        return "layer";
    },
    valueOf: function() {
        trace("  noisy.valueOf()");
        return 3;
    }
};

// Pairs of [label, value].
var values = [
    ["true", true],
    ["false", false],
    ["null", null],
    ["undefined", undefined],
    ["0", 0],
    ["1", 1],
    ["-1", -1],
    ["3.5", 3.5],
    ["259", 259],
    ["NaN", NaN],
    ["Infinity", Infinity],
    ["\"\"", ""],
    ["\"0\"", "0"],
    ["\"3\"", "3"],
    ["\"false\"", "false"],
    ["\"layer\"", "layer"],
    ["\"lAyEr\"", "lAyEr"],
    ["{}", {}],
    ["noisy", noisy],
    ["b", b]
];

trace("// Initial values");
trace("b instanceof Button: " + (b instanceof Button));
trace("typeof: " + typeof b.blendMode + " " + typeof b.filters + " " + typeof b.cacheAsBitmap + " " + typeof b.scale9Grid);
trace(state(b));
trace("");

trace("// blendMode = 0..17");
var r = [];
for (var i = 0; i <= 17; i++) {
    b.blendMode = (i == 10) ? "layer" : "invert";
    b.blendMode = i;
    r.push(i + ":" + b.blendMode);
}
trace(r.join(" "));
trace("");

trace("// blendMode = value");
for (var i = 0; i < values.length; i++) {
    b.blendMode = "invert";
    b.blendMode = values[i][1];
    trace(values[i][0] + ": " + b.blendMode);
}
trace("");

trace("// filters, copies and references");
b.filters = [blur];
trace("[blur]: " + filtersToString(b.filters) + " blurX=" + b.filters[0].blurX);
trace("b.filters == b.filters: " + (b.filters == b.filters));
trace("b.filters[0] == b.filters[0]: " + (b.filters[0] == b.filters[0]));
trace("b.filters[0] == blur: " + (b.filters[0] == blur));
blur.blurX = 7;
trace("after blur.blurX = 7: blurX=" + b.filters[0].blurX);
var got = b.filters;
got[0].blurX = 8;
got.push(glow);
trace("after modifying the returned array: " + filtersToString(b.filters) + " blurX=" + b.filters[0].blurX);
trace("");

trace("// filters = value");
var withExtraKey = [blur];
withExtraKey.extra = glow;
var withHole = [];
withHole[2] = glow;
var arrayLike = {length: 1};
arrayLike[0] = glow;
var filterValues = [
    ["[blur,glow,shadow]", [blur, glow, shadow]],
    ["[]", []],
    ["[blur,{},\"x\",null,undefined,5,glow]", [blur, {}, "x", null, undefined, 5, glow]],
    ["[[glow]]", [[glow]]],
    ["withExtraKey", withExtraKey],
    ["withHole", withHole],
    ["arrayLike", arrayLike],
    ["blur", blur],
    ["null", null],
    ["undefined", undefined],
    ["\"x\"", "x"],
    ["5", 5]
];
for (var i = 0; i < filterValues.length; i++) {
    b.filters = [shadow];
    b.filters = filterValues[i][1];
    trace(filterValues[i][0] + ": " + filtersToString(b.filters));
}
trace("");

trace("// cacheAsBitmap = value, after false and after true");
b.filters = [];
for (var i = 0; i < values.length; i++) {
    b.cacheAsBitmap = false;
    b.cacheAsBitmap = values[i][1];
    var afterFalse = b.cacheAsBitmap;
    b.cacheAsBitmap = true;
    b.cacheAsBitmap = values[i][1];
    trace(values[i][0] + ": " + afterFalse + " " + b.cacheAsBitmap);
}
trace("");

trace("// cacheAsBitmap with filters");
b.cacheAsBitmap = false;
b.filters = [blur];
trace("filters = [blur]: " + b.cacheAsBitmap);
b.cacheAsBitmap = false;
trace("cacheAsBitmap = false: " + b.cacheAsBitmap);
b.filters = [];
trace("filters = []: " + b.cacheAsBitmap);
b.cacheAsBitmap = true;
b.filters = [blur];
b.filters = [];
trace("cacheAsBitmap = true, filters = [blur], filters = []: " + b.cacheAsBitmap);
trace("");

trace("// scale9Grid, copies and references");
var grid = new G.Rectangle(10, 20, 30, 40);
b.scale9Grid = grid;
trace("grid: " + rectToString(b.scale9Grid));
trace("b.scale9Grid == b.scale9Grid: " + (b.scale9Grid == b.scale9Grid));
trace("b.scale9Grid == grid: " + (b.scale9Grid == grid));
grid.x = 5;
trace("after grid.x = 5: " + rectToString(b.scale9Grid));
b.scale9Grid.y = 6;
trace("after b.scale9Grid.y = 6: " + rectToString(b.scale9Grid));
trace("");

trace("// scale9Grid = value");
var gridValues = [
    ["Rectangle(1,2,3,4)", new G.Rectangle(1, 2, 3, 4)],
    ["Rectangle(1.5,2.5,3.5,4.5)", new G.Rectangle(1.5, 2.5, 3.5, 4.5)],
    ["Rectangle(-10,-20,30,40)", new G.Rectangle(-10, -20, 30, 40)],
    ["Rectangle(10,20,-30,-40)", new G.Rectangle(10, 20, -30, -40)],
    ["Rectangle(10,20,0,0)", new G.Rectangle(10, 20, 0, 0)],
    ["Rectangle(0,0,1000,1000)", new G.Rectangle(0, 0, 1000, 1000)],
    ["Rectangle(-1.5,-2.7,3.7,4.2)", new G.Rectangle(-1.5, -2.7, 3.7, 4.2)],
    ["Rectangle(0.9,0.9,0.9,0.9)", new G.Rectangle(0.9, 0.9, 0.9, 0.9)],
    ["Rectangle(0.04,0.06,0.04,0.06)", new G.Rectangle(0.04, 0.06, 0.04, 0.06)],
    ["Rectangle(NaN,0,30,40)", new G.Rectangle(NaN, 0, 30, 40)],
    ["Rectangle(1,2,NaN,NaN)", new G.Rectangle(1, 2, NaN, NaN)],
    ["Rectangle(0,0,2e8,2e8)", new G.Rectangle(0, 0, 2e8, 2e8)],
    ["Rectangle(-2e8,0,30,40)", new G.Rectangle(-2e8, 0, 30, 40)],
    ["Rectangle(1e8,0,1e8,40)", new G.Rectangle(1e8, 0, 1e8, 40)],
    ["Rectangle(-1e8,0,2e8,40)", new G.Rectangle(-1e8, 0, 2e8, 40)],
    ["Rectangle(3e9,0,30,40)", new G.Rectangle(3e9, 0, 30, 40)],
    ["Rectangle(-3e9,0,30,40)", new G.Rectangle(-3e9, 0, 30, 40)],
    ["Rectangle(0,0,5e9,40)", new G.Rectangle(0, 0, 5e9, 40)],
    ["Rectangle()", new G.Rectangle()],
    ["{x:1,y:2,width:3,height:4}", {x: 1, y: 2, width: 3, height: 4}],
    ["{x:1,y:2}", {x: 1, y: 2}],
    ["{}", {}],
    ["null", null],
    ["undefined", undefined],
    ["5", 5],
    ["\"x\"", "x"]
];
for (var i = 0; i < gridValues.length; i++) {
    b.scale9Grid = new G.Rectangle(10, 20, 30, 40);
    b.scale9Grid = gridValues[i][1];
    trace(gridValues[i][0] + ": " + rectToString(b.scale9Grid));
}
b.scale9Grid = null;
trace("");

trace("// Button properties on other objects");
var mc = createEmptyMovieClip("mc", 10);
mc.__proto__ = Button.prototype;
trace("MovieClip: " + state(mc));
mc.blendMode = "invert";
mc.filters = [glow];
mc.cacheAsBitmap = true;
mc.scale9Grid = grid;
mc.__proto__ = MovieClip.prototype;
trace("MovieClip, after setting: " + state(mc));
var o = {};
o.__proto__ = Button.prototype;
trace("Object: " + state(o));
o.blendMode = "invert";
o.filters = [glow];
o.cacheAsBitmap = true;
o.scale9Grid = grid;
trace("Object, after setting: " + state(o) + " own=" + o.hasOwnProperty("blendMode"));
var nb = new Button();
trace("new Button(): " + state(nb));
trace("");

trace("// MovieClip properties on a Button");
b.blendMode = "layer";
b.filters = [blur];
b.scale9Grid = new G.Rectangle(1, 2, 3, 4);
b.__proto__ = MovieClip.prototype;
trace("Button: " + state(b));
b.blendMode = "invert";
b.filters = [glow];
b.scale9Grid = grid;
b.__proto__ = Button.prototype;
trace("Button, after setting: " + state(b));
trace("");

trace("// cacheAsBitmap on the next frames");
b.filters = [];
b.cacheAsBitmap = true;
trace("cacheAsBitmap = true: " + b.cacheAsBitmap);
var frame = 0;
onEnterFrame = function() {
    frame++;
    trace("frame " + frame + ": " + b.cacheAsBitmap);
    if (frame == 1) {
        b.cacheAsBitmap = false;
        trace("cacheAsBitmap = false: " + b.cacheAsBitmap);
    } else {
        delete onEnterFrame;
    }
};
