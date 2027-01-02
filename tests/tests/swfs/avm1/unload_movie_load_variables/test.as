var host = this;
var target = host.createEmptyMovieClip("target", 1);
var frame = 0;
var phase = 0;

target.loadMovie("loaded.swf");

host.onEnterFrame = function() {
    frame++;

    if (phase == 0 && target.loadedReady == true) {
        trace("loaded movie ready");
        target.unloadMovie();
        target.loadVariables("variables.txt");
        phase = 1;
    }

    if (phase == 1 && target.answer != undefined) {
        trace("loaded variable after unload: " + target.answer);
        trace("LOAD_VARIABLES_COMPLETE");
        delete host.onEnterFrame;
    } else if (frame == 70) {
        trace("loadVariables timed out");
        delete host.onEnterFrame;
    }
};
