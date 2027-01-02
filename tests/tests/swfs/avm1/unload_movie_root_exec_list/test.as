stop();

// Put another clip ahead of the root in the AVM1 execution list.
var child = createEmptyMovieClip("child", 1);

child.onUnload = function() {
    trace("child onUnload");
};

this.onUnload = function() {
    trace("root onUnload");
};

var frames = 0;

this.onEnterFrame = function() {
    frames++;

    trace("root onEnterFrame " + frames);

    if (frames == 2) {
        trace("unloading root");
        this.unloadMovie();
        trace("unloadMovie returned");
    }
};
