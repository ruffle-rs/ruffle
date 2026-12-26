trace("sibling unload test started");

var a = this.createEmptyMovieClip("a", 1);
a.mark = "A";

var b = this.createEmptyMovieClip("b", 2);
b.mark = "B";

a.onUnload = function() {
    trace("a onUnload");
};

b.onUnload = function() {
    var currentA = _root.a;
    trace("b onUnload a exists=" + (currentA != undefined));
    trace("b onUnload a.mark=" + (currentA != undefined ? currentA.mark : "missing"));
};

a.unloadMovie();
trace("a unloadMovie returned");
b.unloadMovie();
trace("b unloadMovie returned");

var frames = 0;
this.onEnterFrame = function() {
    frames++;

    if (frames == 3) {
        trace("UNLOAD_MOVIE_SIBLING_STATE_COMPLETE");
        fscommand("quit");
        delete this.onEnterFrame;
    }
};

stop();
