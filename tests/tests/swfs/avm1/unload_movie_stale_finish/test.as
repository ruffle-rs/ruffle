stop();

var host = this;
var constructCalls = 0;
var lastConstructedObject;
var nestedUnloadStarted = false;

MovieClip.prototype.onConstruct = function() {
    if (this._name != "target") {
        return;
    }

    constructCalls++;
    this.constructSerial = constructCalls;
    lastConstructedObject = this;

    trace("target onConstruct " + constructCalls);

    // The first onConstruct is for the dynamically created clip.
    // The second is for its first unloaded state.
    if (constructCalls == 2 && !nestedUnloadStarted) {
        nestedUnloadStarted = true;

        trace("starting loadMovie and second unload");

        this.loadMovie("missing-review-test.swf");
        this.unloadMovie();
    }
};

var clip = host.createEmptyMovieClip("target", 1);
trace("created target");

clip.unloadMovie();
trace("first unloadMovie returned");

var frames = 0;

host.onEnterFrame = function() {
    frames++;

    if (frames == 3) {
        var currentTarget = host.target;

        trace("target onConstruct calls: " + constructCalls);
        trace("target is last constructed object: "
            + (currentTarget == lastConstructedObject));

        if (currentTarget != undefined) {
            trace("published construct serial: "
                + currentTarget.constructSerial);
        }

        if (constructCalls == 3
            && currentTarget == lastConstructedObject
            && currentTarget.constructSerial == 3) {
            trace("STALE_UNLOAD_FINISH_COMPLETE");
        } else {
            trace("STALE_UNLOAD_FINISH_UNEXPECTED");
        }

        delete host.onEnterFrame;
    }
        // loadMovie cancels the current pending unload. The subsequent
        // unloadMovie schedules a new unload while the first unload's
        // finalization action is still pending.
};
