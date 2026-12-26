stop();

var host = this;
var oldCalls = 0;
var newCalls = 0;
var target = host.createEmptyMovieClip("target", 1);

target.method = function() {
    oldCalls++;
};

MovieClip.prototype.onConstruct = function() {
    if (this._name == "target") {
        this.method = function() {
            newCalls++;
        };
    }
};

target.unloadMovie();
trace("unloadMovie returned");

var intervalId = setInterval(target, "method", 100);
trace("setInterval scheduled: " + intervalId);

var frames = 0;
host.onEnterFrame = function() {
    frames++;

    if (frames == 8) {
        clearInterval(intervalId);
        trace("old method called after unload: " + (oldCalls > 0));
        trace("replacement method called after unload: " + (newCalls > 0));
        trace("SET_INTERVAL_AFTER_UNLOAD_COMPLETE");

        delete MovieClip.prototype.onConstruct;
        delete host.onEnterFrame;
    }
};
