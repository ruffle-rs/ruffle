stop();

var host = this;
var frames = 0;
var oldUnloadCalls = 0;
var replacementUnloadCalls = 0;

// Both clips have the same instance name, but occupy different depths.
// The higher-depth clip is the replacement for the old clip's AVM1 path.
var oldClip = host.createEmptyMovieClip("bit", 1);

oldClip.onUnload = function() {
    oldUnloadCalls++;
    trace("old clip onUnload");
};

oldClip.onEnterFrame = function() {
    this.unloadMovie();
    trace("unloadMovie returned");

    this.removeMovieClip();
    trace("removeMovieClip returned");

    delete this.onEnterFrame;
};

var replacementClip = host.createEmptyMovieClip("bit", 2);

replacementClip.onUnload = function() {
    replacementUnloadCalls++;
    trace("replacement clip onUnload");
};

replacementClip.onEnterFrame = function() {
    // Check if this handler should be deleted when the old clip's handler runs.
};

host.onEnterFrame = function() {
    frames++;

    if (frames == 5) {
        trace("old clip onUnload calls: " + oldUnloadCalls);
        trace("replacement clip onUnload calls: " + replacementUnloadCalls);
        trace("replacement onEnterFrame: "
            + typeof(replacementClip.onEnterFrame));
        trace("replacement remains at depth: "
            + (host.getInstanceAtDepth(2) != undefined));
        trace("UNLOAD_MOVIE_REPLACED_TARGET_COMPLETE");

        delete host.onEnterFrame;
    }
};
