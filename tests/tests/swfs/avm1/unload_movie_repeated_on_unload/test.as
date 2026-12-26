var host = this;
if (host.__reviewRepeatedUnloadRan != true) {
    host.__reviewRepeatedUnloadRan = true;
    var unloadCalls = 0;
    var frame = 0;

    function sameNameOnUnload() {
        unloadCalls++;
        trace("onUnload call " + unloadCalls);

        if (unloadCalls == 1) {
            var replacement = host.createEmptyMovieClip("same", 1);
            trace("replacement created: " + (replacement != undefined));
            if (replacement != undefined) {
                replacement.onUnload = sameNameOnUnload;
            }
        }
    }

    var original = host.createEmptyMovieClip("same", 1);
    original.onUnload = sameNameOnUnload;
    original.unloadMovie();

    host.onEnterFrame = function() {
        frame++;
        if (frame == 4) {
            trace("final onUnload calls: " + unloadCalls);
            if (unloadCalls == 1) {
                trace("REPEATED_ONUNLOAD_COMPLETE");
            } else {
                trace("REPEATED_ONUNLOAD_UNEXPECTED");
            }
            delete host.onEnterFrame;
        }
    };
}
