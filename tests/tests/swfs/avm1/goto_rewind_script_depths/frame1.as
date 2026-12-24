// Both test clips run this script; BASE, BOUNDARY_DEPTH and the case
// lists are set by the DoActions before it (see generate.py). Frame 1 runs
// again after the rewind in frame 3, which sets this.rewound first.

function contains(list, value) {
    for (var i = 0; i < list.length; i++) {
        if (list[i] == value) {
            return true;
        }
    }

    return false;
}

function depthOf(caseNumber) {
    if (contains(BOUNDARY_CASES, caseNumber)) {
        return BOUNDARY_DEPTH;
    }

    return BASE + 10 * caseNumber;
}

function describe(timeline, object) {
    if (object == undefined) {
        return "undefined";
    }

    // getInstanceAtDepth returns the clip itself for a depth that holds a
    // shape, a static text or a morph shape (cases 46-53, 61 and 62).
    if (object == timeline) {
        return "the clip itself";
    }

    return object._name
        + " markedOnFrame=" + object.markedOnFrame
        + " x=" + object._x
        + " y=" + object._y
        + " alpha=" + object._alpha
        + " customVar=" + object.customVar;
}

// Clips with nothing in them report an xMin above this ("bounds=empty").
var EMPTY_BOUNDS_MIN = 1000000;

function describeBounds(clip) {
    var bounds = clip.getBounds(clip);

    if (bounds.xMin > EMPTY_BOUNDS_MIN) {
        return "empty";
    }

    return bounds.xMin + "," + bounds.yMin + " " + bounds.xMax + "," + bounds.yMax;
}

function traceObjectAt(timeline, label, depth) {
    var object = timeline.getInstanceAtDepth(depth);
    trace(label + ", depth " + depth + ": " + describe(timeline, object));
}

function traceTimelineCases(timeline) {
    for (var i = 0; i < TIMELINE_CASES.length; i++) {
        var caseNumber = TIMELINE_CASES[i];
        traceObjectAt(timeline, "case " + caseNumber, depthOf(caseNumber));

        if (contains(PLUS_FIVE_CASES, caseNumber)) {
            traceObjectAt(timeline, "case " + caseNumber, depthOf(caseNumber) + 5);
        }
    }
}

function traceNestedCases(timeline) {
    for (var i = 0; i < NESTED_CASES.length; i++) {
        var caseNumber = NESTED_CASES[i];
        var clip = timeline["clip" + caseNumber];
        var depth = depthOf(caseNumber);
        var line = "case " + caseNumber + " in " + clip._name + ", depth " + depth + ": "
            + describe(clip, clip.getInstanceAtDepth(depth))
            + " bounds=" + describeBounds(clip)
            + " chars=" + clip.getTextSnapshot().getCount();

        // getBounds doesn't depend on the ratio of a morph shape, but (15, 15)
        // is outside its box at ratio 0 and inside it at ratio 65535.
        if (contains(MORPH_CASES, caseNumber)) {
            line += " hit=" + clip.hitTest(15, 15, true);
        }

        trace(line);
    }
}

function traceRewindClip(clip) {
    for (var i = 0; i < REWIND_CLIP_CASES.length; i++) {
        var caseNumber = REWIND_CLIP_CASES[i];
        traceObjectAt(clip, "case " + caseNumber + " in " + clip._name, depthOf(caseNumber));
    }
}

function traceDepths(timeline, section) {
    trace("== " + timeline._name + ": " + section);
    traceTimelineCases(timeline);
    traceNestedCases(timeline);
    traceRewindClip(timeline.toFrame3);
    traceRewindClip(timeline.toFrame4);
}

function markObjects(timeline, frame) {
    for (var i = 0; i < MARKED_CASES.length; i++) {
        var object = timeline.getInstanceAtDepth(depthOf(MARKED_CASES[i]));

        if (object != undefined && object.markedOnFrame == undefined) {
            object.markedOnFrame = frame;
        }
    }
}

if (this.rewound) {
    traceDepths(this, "frame 1 after rewind");
} else {
    traceDepths(this, "frame 1");
    markObjects(this, 1);
}
