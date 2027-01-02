stop();

var target = this.createEmptyMovieClip("target", 1);
target.tag = "t";

var loadVars = new LoadVars();
var receivedData = false;

loadVars.onData = function(data) {
    trace("LoadVars.onData: " + data);
    trace("target before unload: " + target.tag);

    target.unloadMovie();

    trace("target immediately after unloadMovie: " + target.tag);
    receivedData = true;
};

loadVars.load("variables.txt");

var framesAfterOnData = 0;

this.onEnterFrame = function() {
    if (!receivedData) {
        return;
    }

    framesAfterOnData++;
    trace("onEnterFrame " + framesAfterOnData + ": " + target.tag);

    if (framesAfterOnData == 2) {
        if (target.tag == undefined) {
            trace("LOADVARS_ONDATA_UNLOAD_TIMING_COMPLETE");
        } else {
            trace("LOADVARS_ONDATA_UNLOAD_TIMING_FAILED");
        }

        delete this.onEnterFrame;
    }
};
