stop();

var target = _root.createEmptyMovieClip("target", 1);
target.tag = "t";

var intervalRan = false;
var intervalId;

intervalId = setInterval(function() {
    clearInterval(intervalId);

    trace("setInterval callback before unload: " + target.tag);

    target.unloadMovie();

    trace("setInterval callback after unloadMovie: " + target.tag);

    intervalRan = true;
}, 20);

var framesAfterInterval = 0;

_root.onEnterFrame = function() {
    if (!intervalRan) {
        return;
    }

    framesAfterInterval++;

    trace("onEnterFrame " + framesAfterInterval + ": " + target.tag);

    if (framesAfterInterval == 2) {
        delete this.onEnterFrame;
    }
};
