// Tests functions that take an object argument with a reference to a clip
// whose name now also belongs to another clip, called directly and through
// `apply`. Arguments passed through an `apply` array reach the function as
// clip references, not as objects.
//
// For each case, `ref` is taken from a clip named `name`, and then another
// clip with the same name is created at a lower depth. The two clips have
// different property values, and each case traces which of them the
// function used.

function setup(name, depth) {
    var older = createEmptyMovieClip(name, depth);
    var ref = _root[name];
    var newer = createEmptyMovieClip(name, depth - 1);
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

createEmptyMovieClip("container", 1);
container._x = 100;

var clips = setup("point", 11);
var ref = clips.ref;
var older = clips.older;
var newer = clips.newer;
older.x = 1;
older.y = 1;
newer.x = 2;
newer.y = 2;
trace("_root.point: " + _root.point.tag);
container.localToGlobal(ref);
trace("localToGlobal: older.x: " + older.x + ", newer.x: " + newer.x);

var clips = setup("args", 21);
var ref = clips.ref;
clips.older.length = 1;
clips.older[0] = "older";
clips.newer.length = 1;
clips.newer[0] = "newer";
trace("Function.apply: " + first.apply(null, ref));
trace("Function.apply through apply: " + first.apply.apply(first, [null, ref]));

var clips = setup("matrix", 31);
var ref = clips.ref;
clips.older.length = 1;
clips.older[0] = 1;
clips.newer.length = 1;
clips.newer[0] = 2;
var filter = new flash.filters.ColorMatrixFilter(ref);
trace("ColorMatrixFilter: " + filter.matrix[0]);

var clips = setup("style", 41);
var ref = clips.ref;
clips.older.color = "#000001";
clips.newer.color = "#000002";
var styleSheet = new TextField.StyleSheet();
trace("StyleSheet.transform: " + styleSheet.transform(ref).color);
trace("StyleSheet.transform through apply: " + styleSheet.transform.apply(styleSheet, [ref]).color);

var clips = setup("init", 51);
var ref = clips.ref;
attachMovie("symbol", "attached", 100, ref);
trace("attachMovie: " + attached.tag);
attachMovie.apply(this, ["symbol", "attachedThroughApply", 101, ref]);
trace("attachMovie through apply: " + attachedThroughApply.tag);

var clips = setup("thisArg", 56);
var ref = clips.ref;
trace("Function.call: " + getTag.call(ref));

var intervals = {};

function tick(label) {
    trace(label + ": " + this.tag);
    clearInterval(intervals[label]);
}

var clips = setup("timer", 61);
var ref = clips.ref;
clips.older.tick = tick;
clips.newer.tick = tick;
intervals["setInterval"] = setInterval(ref, "tick", 1, "setInterval");

var clips = setup("timerThroughApply", 66);
var ref = clips.ref;
clips.older.tick = tick;
clips.newer.tick = tick;
intervals["setInterval through apply"] = setInterval.apply(null, [ref, "tick", 1, "setInterval through apply"]);

var clips = setup("timeout", 71);
var ref = clips.ref;
clips.older.tick = tick;
clips.newer.tick = tick;
setTimeout(ref, "tick", 1, "setTimeout");

var clips = setup("timeoutThroughApply", 76);
var ref = clips.ref;
clips.older.tick = tick;
clips.newer.tick = tick;
setTimeout.apply(null, [ref, "tick", 1, "setTimeout through apply"]);

var frames = 0;
onEnterFrame = function() {
    frames++;

    if (frames == 2) {
        trace("Done");
        delete onEnterFrame;
    }
};
