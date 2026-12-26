stop();

var host = this;
var target = host.createEmptyMovieClip("target", 1);
var frame = 0;
var started = false;

target.loadMovie("loaded.swf");

host.onEnterFrame = function() {
    frame++;

    if (!started && target.loadedReady == true) {
        started = true;
        trace("loaded movie ready");

        target.unloadMovie();
        target.customValue = "after first unload";
        target.loadMovie("missing-review-test.swf");
        target.customValue = "after missing-file load";
        target.unloadMovie();
    } else if (started && frame >= 5) {
        var customType = typeof(target.customValue);
        trace("customValue after retry unload: " + customType);
        if (customType == "undefined") {
            trace("MISSING_LOAD_UNLOAD_COMPLETE");
        } else {
            trace("MISSING_LOAD_UNLOAD_UNEXPECTED");
        }
        delete host.onEnterFrame;
    } else if (!started && frame == 60) {
        trace("loaded movie timed out");
        trace("MISSING_LOAD_UNLOAD_TIMEOUT");
        delete host.onEnterFrame;
    }
};
