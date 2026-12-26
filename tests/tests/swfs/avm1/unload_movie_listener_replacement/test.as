var host = this;
if (host.__reviewListenerReplacementRan != true) {
    host.__reviewListenerReplacementRan = true;

    var listener = host.createEmptyMovieClip("listener", 1);
    var oldCalls = 0;
    var newCalls = 0;
    var frame = 0;

    listener.onMouseDown = function() {
        oldCalls++;
        trace("old listener handler");
    };
    Mouse.addListener(listener);

    listener.unloadMovie();

    host.onEnterFrame = function() {
        frame++;
        if (frame == 3) {
            // Assign the new handler only after the unloaded clip has been
            // replaced, then broadcast through the listener object registered
            // before the unload.
            listener.onMouseDown = function() {
                newCalls++;
                trace("new listener handler");
            };

            Mouse.broadcastMessage("onMouseDown");
            trace("old listener calls: " + oldCalls);
            trace("new listener calls: " + newCalls);

            if (oldCalls == 0 && newCalls == 1) {
                trace("LISTENER_REPLACEMENT_COMPLETE");
            } else {
                trace("LISTENER_REPLACEMENT_UNEXPECTED");
            }
            delete host.onEnterFrame;
        }
    };
}
