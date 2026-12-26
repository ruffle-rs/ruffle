stop();

var host = this;
var target = host.createEmptyMovieClip("target", 1);
var phase = 0;
var frame = 0;
var unloadCalls = 0;

target.loadMovie("loaded.swf");

host.onEnterFrame = function() {
    frame++;
    if (phase == 0 && target.loadedReady == true) {
        trace("loaded movie ready");
        target.onUnload = function() {
            unloadCalls++;
            trace("loaded clip onUnload");
        };
        target.unloadMovie();
        target.loadMovie("replacement.swf");
        phase = 1;
    }

    if (phase == 1 && target.replacementReady == true) {
        trace("replacement movie ready");
        trace("onUnload calls: " + unloadCalls);
        trace("SAME_FRAME_RELOAD_COMPLETE");
        delete host.onEnterFrame;
    } else if (frame == 80) {
        trace("same-frame reload timed out; phase=" + phase);
        trace("onUnload calls: " + unloadCalls);
        trace("SAME_FRAME_RELOAD_COMPLETE");
        delete host.onEnterFrame;
    }
};
