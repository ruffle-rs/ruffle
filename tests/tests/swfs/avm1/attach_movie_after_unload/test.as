function attachMovieToTest() {
    // Attach directly to a MovieClip after it has been unloaded.
    var directClip = test_mc.attachMovie("testclip", "direct_mc", 1);
    trace("direct attachMovie succeeded: " + (directClip != undefined));
    trace("direct child exists: " + (test_mc.direct_mc != undefined));

    // Also test attaching to a new child created inside the unloaded clip.
    var nestedParent = test_mc.createEmptyMovieClip("test2_mc", 2);
    trace("nested parent created: " + (nestedParent != undefined));
    if (nestedParent != undefined) {
        var nestedClip = nestedParent.attachMovie("testclip", "test3_mc", 1);
        trace("nested attachMovie succeeded: " + (nestedClip != undefined));
        trace("nested child exists: " + (nestedParent.test3_mc != undefined));
    }
}

var test_mc = this.createEmptyMovieClip("test_mc", this.getNextHighestDepth());
test_mc.unloadMovie();
attachMovieToTest();
