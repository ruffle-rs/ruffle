stop();

loadMovieNum("target.swf", 1);

var frames = 0;
var unloadRequested = false;

this.onEnterFrame = function() {
    frames++;

    if (!unloadRequested && _level1 != undefined && _level1.ready == true) {
        unloadRequested = true;
        trace("DRIVER_REQUESTING_LEVEL1_UNLOAD");
        unloadMovieNum(1);
        trace("DRIVER_UNLOADMOVIENUM_RETURNED");
    }

    if (frames == 14) {
        trace("ROOT_LEVEL_CHILD_UNLOAD_COMPLETE");
        fscommand("quit");
        delete this.onEnterFrame;
    }
};
