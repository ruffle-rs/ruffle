stop();

var host = this;
var clip = host.createEmptyMovieClip("target", 1);
var unloadCalls = 0;

clip.onUnload = function() {
    unloadCalls++;
    trace("target onUnload");
};

trace("target at depth before unload: " + (host.getInstanceAtDepth(1) != undefined));

clip.unloadMovie();
trace("unloadMovie returned");

clip.removeMovieClip();
trace("removeMovieClip returned");

var frames = 0;
host.onEnterFrame = function() {
    frames++;

    if (frames == 1) {
        trace("target at depth after first frame: "
            + (host.getInstanceAtDepth(1) != undefined));
        trace("onUnload calls after first frame: " + unloadCalls);
    }

    if (frames == 3) {
        trace("target at depth after removal: "
            + (host.getInstanceAtDepth(1) != undefined));
        trace("target property still resolves: " + (host.target != undefined));
        trace("total onUnload calls: " + unloadCalls);
        trace("UNLOAD_REMOVE_SAME_FRAME_COMPLETE");
        delete host.onEnterFrame;
    }
};
