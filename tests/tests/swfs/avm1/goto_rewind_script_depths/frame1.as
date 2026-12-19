// Both test clips run this script; BASE and the case lists are set by
// the DoActions before it (see generate.py). Frame 1 runs again after
// the rewind in frame 3, which sets this.rewound first.

function depthOf(caseNumber) {
    return BASE + 10 * caseNumber;
}

function contains(list, value) {
    for (var i = 0; i < list.length; i++) {
        if (list[i] == value) {
            return true;
        }
    }

    return false;
}

function describe(timeline, object) {
    if (object == undefined) {
        return "undefined";
    }

    // getInstanceAtDepth returns the clip itself for a depth that holds a
    // shape or a static text (cases 46-53).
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
        trace("case " + caseNumber + " in " + clip._name + ", depth " + depth + ": "
            + describe(clip, clip.getInstanceAtDepth(depth))
            + " bounds=" + describeBounds(clip)
            + " chars=" + clip.getTextSnapshot().getCount());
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
