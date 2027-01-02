trace("MovieClipLoader unload from progress callback");
stop();

var frame = 0;
var progressReceived = false;
var completeReceived = false;
var initReceived = false;
var errorReceived = false;
var unloadReceived = false;

var target = this.createEmptyMovieClip("target", 1);
target.onUnload = function() {
    unloadReceived = true;
    trace("target onUnload");
};

var loader = new MovieClipLoader();
var listener = {};

listener.onLoadStart = function(clip) {
    trace("onLoadStart");
};

listener.onLoadProgress = function(clip, loadedBytes, totalBytes) {
    if (!progressReceived) {
        progressReceived = true;
        trace("onLoadProgress");
        clip.unloadMovie();
        trace("unloadMovie returned from onLoadProgress");
    }
};

listener.onLoadComplete = function(clip, httpStatus) {
    completeReceived = true;
    trace("onLoadComplete status=" + httpStatus);
};

listener.onLoadInit = function(clip) {
    initReceived = true;
    trace("onLoadInit marker=" + clip.loadedMarker);
};

listener.onLoadError = function(clip, errorCode, httpStatus) {
    errorReceived = true;
    trace("onLoadError " + errorCode + " " + httpStatus);
};

loader.addListener(listener);
loader.loadClip("child.swf", target);
trace("loadClip returned");

this.onEnterFrame = function() {
    frame++;
    if (frame == 24) {
        trace("summary progress received=" + progressReceived);
        trace("summary complete received=" + completeReceived);
        trace("summary init received=" + initReceived);
        trace("summary error received=" + errorReceived);
        trace("summary unload received=" + unloadReceived);
        trace("summary target marker=" + target.loadedMarker);
        trace("summary target frames=" + target._framesloaded + "/" + target._totalframes);
        trace("MCL_PROGRESS_ONCE_COMPLETE");
        delete this.onEnterFrame;
    }
};
