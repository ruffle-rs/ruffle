function gotoAndTraceRewindClip(timeline, clip, frame) {
    clip.gotoAndStop(frame);
    trace("-- " + timeline._name + ": " + clip._name + " after gotoAndStop(" + frame + ")");
    traceRewindClip(clip);
}

traceDepths(this, "frame 3");
markObjects(this, 3);

gotoAndTraceRewindClip(this, toFrame3, 3);
gotoAndTraceRewindClip(this, toFrame3, 2);
gotoAndTraceRewindClip(this, toFrame4, 4);
gotoAndTraceRewindClip(this, toFrame4, 2);

for (var i = 0; i < NESTED_CASES.length; i++) {
    this["clip" + NESTED_CASES[i]].gotoAndStop(1);
}

this.rewound = true;
gotoAndStop(1);
traceDepths(this, "after gotoAndStop(1)");

var enterFrameCount = 0;
this.onEnterFrame = function () {
    enterFrameCount++;
    traceDepths(this, "enterFrame " + enterFrameCount);

    if (enterFrameCount == 2) {
        delete this.onEnterFrame;
        trace("== " + this._name + ": done");
    }
};
