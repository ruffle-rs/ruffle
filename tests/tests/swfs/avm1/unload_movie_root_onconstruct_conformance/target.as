stop();
trace("target level loaded");

MovieClip.prototype.onConstruct = function() {
    if (this == _root) {
        trace("target root onConstruct");
    } else {
        trace("target child onConstruct");
    }
};

var child = createEmptyMovieClip("child", 1);

var unloadRequested = false;
onEnterFrame = function() {
    if (unloadRequested) {
        return;
    }

    unloadRequested = true;
    trace("requesting target root unload");
    _root.unloadMovie();
    trace("target root unloadMovie returned");
};
