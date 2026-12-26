// Keep the test driver in level 0. Unloading the target level must not
// stop the driver before it can emit the completion marker.
stop();
loadMovieNum("target.swf", 1);

var ticks = 0;
onEnterFrame = function() {
    ticks++;
    if (ticks == 12) {
        trace("ROOT_UNLOAD_ONCONSTRUCT_COMPLETE");
        fscommand("quit");
        delete onEnterFrame;
    }
};
