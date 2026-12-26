function attachMovieToTest() {
    var directClip = test_mc.attachMovie("testclip", "direct_mc", 1);
    trace("direct attachMovie succeeded: " + (directClip != undefined));
    trace("direct child exists: " + (test_mc.direct_mc != undefined));

    var nestedParent = test_mc.createEmptyMovieClip("test2_mc", 2);
    trace("nested parent created: " + (nestedParent != undefined));
    if (nestedParent != undefined) {
        var nestedClip = nestedParent.attachMovie("testclip", "test3_mc", 1);
        trace("nested attachMovie succeeded: " + (nestedClip != undefined));
        trace("nested child exists: " + (nestedParent.test3_mc != undefined));
    }
}

var host = this;
if (host.__reviewAttachAfterUnloadRan != true) {
    host.__reviewAttachAfterUnloadRan = true;
    var test_mc = host.createEmptyMovieClip("test_mc", host.getNextHighestDepth());
    test_mc.unloadMovie();
    attachMovieToTest();

    var frame = 0;
    host.onEnterFrame = function() {
        frame++;
        if (frame == 3) {
            trace("direct child remains after delay: " + (test_mc.direct_mc != undefined));
            trace("nested parent remains after delay: " + (test_mc.test2_mc != undefined));
            trace("nested child remains after delay: "
                + (test_mc.test2_mc != undefined && test_mc.test2_mc.test3_mc != undefined));
            trace("ATTACH_AFTER_UNLOAD_COMPLETE");
            delete host.onEnterFrame;
        }
    };
}
