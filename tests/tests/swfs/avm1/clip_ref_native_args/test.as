function makeArrayClip(name, values) {
    var clip = _root.createEmptyMovieClip(name, _root.getNextHighestDepth());
    clip.length = values.length;

    for (var i = 0; i < values.length; i++) {
        clip[i] = values[i];
    }

    return clip;
}

function describeArguments() {
    return arguments.length + ": " + arguments.join(", ");
}

function testObjects(container) {
    trace("// Objects");

    _root.createEmptyMovieClip("pointClip", _root.getNextHighestDepth());
    var pointClip = _root.pointClip;

    function resetPoint() {
        pointClip.x = 10;
        pointClip.y = 20;
    }

    function showPoint(label) {
        trace(label + ": " + pointClip.x + ", " + pointClip.y);
    }

    resetPoint();
    container.localToGlobal(pointClip);
    showPoint("localToGlobal");
    container.globalToLocal(pointClip);
    showPoint("globalToLocal");

    resetPoint();
    container.localToGlobal.call(container, pointClip);
    showPoint("localToGlobal.call");
    container.globalToLocal.call(container, pointClip);
    showPoint("globalToLocal.call");

    resetPoint();
    container.localToGlobal.apply(container, [pointClip]);
    showPoint("localToGlobal.apply");
    container.globalToLocal.apply(container, [pointClip]);
    showPoint("globalToLocal.apply");

    resetPoint();
    var mapBitmap = new flash.display.BitmapData(2, 2, true, 0);
    var displacement = new flash.filters.DisplacementMapFilter(mapBitmap, pointClip, 1, 2, 3, 4);
    trace("DisplacementMapFilter constructor: " + displacement.mapPoint);
    displacement = new flash.filters.DisplacementMapFilter(mapBitmap, new flash.geom.Point(1, 2), 1, 2, 3, 4);
    displacement.mapPoint = pointClip;
    trace("DisplacementMapFilter property: " + displacement.mapPoint);

    _root.createEmptyMovieClip("initClip", _root.getNextHighestDepth());
    var initClip = _root.initClip;
    initClip.foo = "clip";
    var attachedFromClip = _root.attachMovie("symbol", "attachedFromClip", _root.getNextHighestDepth(), initClip);
    trace("attachMovie with a clip: " + attachedFromClip.foo);
    var duplicatedFromClip = attachedFromClip.duplicateMovieClip("duplicatedFromClip", _root.getNextHighestDepth(), initClip);
    trace("duplicateMovieClip with a clip: " + duplicatedFromClip.foo);
    var attachedFromObject = _root.attachMovie("symbol", "attachedFromObject", _root.getNextHighestDepth(), {foo: "object"});
    trace("attachMovie with an object: " + attachedFromObject.foo);
    trace("");
}

function testArrays() {
    trace("// Arrays");

    var matrixValues = [];

    for (var i = 0; i < 20; i++) {
        matrixValues.push(i + 1);
    }

    var matrixClip = makeArrayClip("matrixClip", matrixValues);
    var colorsClip = makeArrayClip("colorsClip", [0xFF0000, 0x00FF00]);
    var alphasClip = makeArrayClip("alphasClip", [0.25, 0.5]);
    var ratiosClip = makeArrayClip("ratiosClip", [10, 200]);
    var argsClip = makeArrayClip("argsClip", ["clip0", "clip1"]);

    var colorMatrix = new flash.filters.ColorMatrixFilter(matrixClip);
    trace("ColorMatrixFilter constructor: " + colorMatrix.matrix);
    colorMatrix = new flash.filters.ColorMatrixFilter();
    colorMatrix.matrix = matrixClip;
    trace("ColorMatrixFilter property: " + colorMatrix.matrix);

    var glow = new flash.filters.GradientGlowFilter(4, 45, colorsClip, alphasClip, ratiosClip);
    trace("GradientGlowFilter constructor: colors: " + glow.colors + ", alphas: " + glow.alphas + ", ratios: " + glow.ratios);
    glow = new flash.filters.GradientGlowFilter(4, 45, [1, 2], [1, 1], [0, 255]);
    glow.alphas = alphasClip;
    glow.ratios = ratiosClip;
    trace("GradientGlowFilter alphas and ratios properties: alphas: " + glow.alphas + ", ratios: " + glow.ratios);
    glow.colors = colorsClip;
    trace("GradientGlowFilter colors property: colors: " + glow.colors + ", alphas: " + glow.alphas + ", ratios: " + glow.ratios);

    var argsObject = {length: 2};
    argsObject[0] = "object0";
    argsObject[1] = "object1";
    trace("Function.apply with a clip: " + describeArguments.apply(null, argsClip));
    trace("Function.apply with an object: " + describeArguments.apply(null, argsObject));
    trace("Function.apply with an array: " + describeArguments.apply(null, ["array0", "array1"]));
    trace("");
}

function testRemovedClip() {
    trace("// A reference to a removed clip, with a new clip at its path");

    var removedDepth = _root.getNextHighestDepth();
    _root.createEmptyMovieClip("removedClip", removedDepth);
    var removed = _root.removedClip;
    removed.foo = "removed";
    removed.removeMovieClip();
    _root.createEmptyMovieClip("removedClip", removedDepth).foo = "new";
    var attachedFromRemoved = _root.attachMovie("symbol", "attachedFromRemoved", _root.getNextHighestDepth(), removed);
    trace("attachMovie: " + attachedFromRemoved.foo);
    var duplicatedFromRemoved = _root.attachedFromClip.duplicateMovieClip("duplicatedFromRemoved", _root.getNextHighestDepth(), removed);
    trace("duplicateMovieClip: " + duplicatedFromRemoved.foo);
    trace("");
}

// `ref` is taken from a clip named `name`, and then another clip with the
// same name is created at a lower depth. The two clips have different
// `tag` values.
function setup(name) {
    var depth = _root.getNextHighestDepth() + 1;
    var older = _root.createEmptyMovieClip(name, depth);
    var ref = _root[name];
    var newer = _root.createEmptyMovieClip(name, depth - 1);
    older.tag = "older";
    newer.tag = "newer";
    return {ref: ref, older: older, newer: newer};
}

function first() {
    return arguments[0];
}

function getTag() {
    return this.tag;
}

function testShadowedClip(container) {
    trace("// A reference to a clip whose name now also belongs to a newer clip");

    var clips = setup("stalePoint");
    clips.older.x = 1;
    clips.older.y = 1;
    clips.newer.x = 2;
    clips.newer.y = 2;
    trace("_root.stalePoint: " + _root.stalePoint.tag);
    container.localToGlobal(clips.ref);
    trace("localToGlobal: older.x: " + clips.older.x + ", newer.x: " + clips.newer.x);

    clips = setup("staleArgs");
    clips.older.length = 1;
    clips.older[0] = "older";
    clips.newer.length = 1;
    clips.newer[0] = "newer";
    trace("Function.apply: " + first.apply(null, clips.ref));
    trace("Function.apply through apply: " + first.apply.apply(first, [null, clips.ref]));

    clips = setup("staleMatrix");
    clips.older.length = 1;
    clips.older[0] = 1;
    clips.newer.length = 1;
    clips.newer[0] = 2;
    var filter = new flash.filters.ColorMatrixFilter(clips.ref);
    trace("ColorMatrixFilter: " + filter.matrix[0]);

    clips = setup("staleStyle");
    clips.older.color = "#000001";
    clips.newer.color = "#000002";
    var styleSheet = new TextField.StyleSheet();
    trace("StyleSheet.transform: " + styleSheet.transform(clips.ref).color);
    trace("StyleSheet.transform through apply: " + styleSheet.transform.apply(styleSheet, [clips.ref]).color);

    clips = setup("staleInit");
    var attached = _root.attachMovie("symbol", "attachedFromStale", _root.getNextHighestDepth(), clips.ref);
    trace("attachMovie: " + attached.tag);
    attached = _root.attachMovie.apply(_root, ["symbol", "attachedFromStaleThroughApply", _root.getNextHighestDepth(), clips.ref]);
    trace("attachMovie through apply: " + attached.tag);

    clips = setup("staleThis");
    trace("Function.call: " + getTag.call(clips.ref));
}

// The timers trace on later frames.
var intervals = {};

function tick(label) {
    trace(label + ": " + this.tag);
    clearInterval(intervals[label]);
}

function setupTimer(name) {
    var clips = setup(name);
    clips.older.tick = tick;
    clips.newer.tick = tick;
    return clips.ref;
}

function testShadowedClipTimers() {
    intervals["setInterval"] = setInterval(setupTimer("staleInterval"), "tick", 1, "setInterval");
    intervals["setInterval through apply"] = setInterval.apply(null, [setupTimer("staleIntervalThroughApply"), "tick", 1, "setInterval through apply"]);
    setTimeout(setupTimer("staleTimeout"), "tick", 1, "setTimeout");
    setTimeout.apply(null, [setupTimer("staleTimeoutThroughApply"), "tick", 1, "setTimeout through apply"]);
}

var container = createEmptyMovieClip("container", getNextHighestDepth());
container._x = 100;
container._y = 50;

testObjects(container);
testArrays();
testRemovedClip();
testShadowedClip(container);
testShadowedClipTimers();

var frames = 0;
onEnterFrame = function() {
    frames++;

    if (frames == 2) {
        trace("// Done");
        delete onEnterFrame;
    }
};
