var rootFrames = 0;

_root.onEnterFrame = function() {
    trace("_root.onEnterFrame");
    rootFrames++;

    if (rootFrames == 5) {
        trace("UNLOAD_RERUN_COMPLETE");
        delete _root.onEnterFrame;
    }
};

var clip = _root.attachMovie("clip", "clip", 1);
trace("clip attached: " + (clip != undefined));
