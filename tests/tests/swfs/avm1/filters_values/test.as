// Tests which elements the filters setter takes from arrays and array-like
// objects, on a MovieClip, a Button and a TextField.
//
// test.swf (from test.swfasm) places a Button with a 100x100 shape as `b`.
//
// Before assigning a tested value, each case first assigns [shadow], so that
// an ignored assignment can be told apart from one that clears the filters.

var F = flash.filters;
var blur = new F.BlurFilter();
var glow = new F.GlowFilter();
var shadow = new F.DropShadowFilter();

function filterName(f) {
    if (f instanceof F.BlurFilter) return "blur";
    if (f instanceof F.GlowFilter) return "glow";
    if (f instanceof F.DropShadowFilter) return "shadow";
    return typeof f;
}

function filtersToString(fs) {
    var r = [];
    for (var i = 0; i < fs.length; i++) {
        r.push(filterName(fs[i]));
    }
    return "[" + r.join(",") + "]";
}

function arrayLike(length, a0, a1, a2) {
    var o = {length: length};
    if (a0 !== undefined) o[0] = a0;
    if (a1 !== undefined) o[1] = a1;
    if (a2 !== undefined) o[2] = a2;
    return o;
}

var withExtraKey = [blur];
withExtraKey.extra = glow;
var withHole = [];
withHole[2] = glow;
var outOfOrder = [];
outOfOrder[1] = glow;
outOfOrder[0] = blur;
var shortened = [blur, glow];
shortened.length = 1;
var hiddenElement = [blur, glow];
ASSetPropFlags(hiddenElement, "1", 1);
// A length just above the i32 range.
var hugeLength = {length: 2147483648};
hugeLength[0] = glow;
// A long array-like object with only a few elements, one of them past the
// end, and one under a key that isn't an index.
var sparse = {length: 1000000};
sparse[0] = glow;
sparse[999999] = blur;
sparse[1000000] = shadow;
sparse["05"] = shadow;
var noLength = {};
noLength[0] = glow;

// An array-like object that traces when its length and elements are read.
var noisy = {};
noisy.addProperty("length", function() {
    trace("  get length");
    return 2;
}, null);
noisy.addProperty("0", function() {
    trace("  get 0");
    return blur;
}, null);
noisy.addProperty("1", function() {
    trace("  get 1");
    return glow;
}, null);
trace("noisy.length: " + noisy.length + ", noisy[0]: " + filterName(noisy[0]));
trace("");

// Only the length, or only the elements, are getters.
var noisyLength = {};
noisyLength.addProperty("length", function() {
    trace("  get length");
    return 1;
}, null);
noisyLength[0] = glow;
var noisyElement = {length: 1};
noisyElement.addProperty("0", function() {
    trace("  get 0");
    return glow;
}, null);

// The length and elements come from the prototype.
var inherited = {};
inherited.__proto__ = arrayLike(1, glow);

// Pairs of [label, value].
var values = [
    ["[blur,glow,shadow]", [blur, glow, shadow]],
    ["withExtraKey", withExtraKey],
    ["withHole", withHole],
    ["outOfOrder", outOfOrder],
    ["shortened", shortened],
    ["hiddenElement", hiddenElement],
    ["arrayLike(1, glow)", arrayLike(1, glow)],
    ["arrayLike(3, glow, undefined, blur)", arrayLike(3, glow, undefined, blur)],
    ["arrayLike(1, glow, blur)", arrayLike(1, glow, blur)],
    ["arrayLike(\"2\", glow, blur)", arrayLike("2", glow, blur)],
    ["arrayLike(1.5, glow, blur)", arrayLike(1.5, glow, blur)],
    ["arrayLike(-1, glow)", arrayLike(-1, glow)],
    ["arrayLike(NaN, glow)", arrayLike(NaN, glow)],
    ["hugeLength", hugeLength],
    ["sparse", sparse],
    ["noLength", noLength],
    ["blur", blur],
    ["noisy", noisy],
    ["noisyLength", noisyLength],
    ["noisyElement", noisyElement],
    ["inherited", inherited]
];

var mc = createEmptyMovieClip("mc", 10);
createTextField("tf", 11, 0, 0, 100, 100);
var targets = [["MovieClip", mc], ["Button", b], ["TextField", tf]];

for (var t = 0; t < targets.length; t++) {
    var name = targets[t][0];
    var o = targets[t][1];
    trace("// " + name + ".filters = value");
    for (var i = 0; i < values.length; i++) {
        o.filters = [shadow];
        o.filters = values[i][1];
        trace(values[i][0] + ": " + filtersToString(o.filters));
    }
    trace("");
}
