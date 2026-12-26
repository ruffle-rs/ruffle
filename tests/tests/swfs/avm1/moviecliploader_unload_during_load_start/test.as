trace("moviecliploader unload test started");

var frame = 0;
var progressCount = 0;
var completeReceived = false;
var initReceived = false;
var errorReceived = false;
var initFrame = -1;

var target = this.createEmptyMovieClip("target", 1);
var loader = new MovieClipLoader();
var listener = {};

this.onEnterFrame = function() {
    frame++;

    // The local fixture has completed its first frame; unload must still
    // happen after the MovieClipLoader callbacks.
    if (initFrame >= 0 && frame - initFrame >= 20) {
        var loaded = target.loaded;
        var totalFrames = target._totalframes;
        var targetUnloaded =
            loaded == undefined && totalFrames == 0;

        trace("progress callbacks: " + progressCount);
        trace("complete received: " + completeReceived);
        trace("init received: " + initReceived);
        trace("error received: " + errorReceived);

        trace("after 20 frames: loaded=" + loaded
            + " totalframes=" + totalFrames);
        trace("target unloaded: " + targetUnloaded);

        if (targetUnloaded) {
            trace("MOVIECLIPLOADER_UNLOAD_IN_LOAD_START_COMPLETE");
        } else {
            trace("MOVIECLIPLOADER_UNLOAD_IN_LOAD_START_FAILED");
        }

        delete this.onEnterFrame;
    }
};

listener.onLoadStart = function(clip) {
    trace("start");
    clip.unloadMovie();
    trace("unloadMovie returned from onLoadStart");
};

listener.onLoadProgress = function(clip, loadedBytes, totalBytes) {
    progressCount++;
    trace("progress");
};

listener.onLoadComplete = function(clip, httpStatus) {
    completeReceived = true;
    trace("complete");
};

listener.onLoadInit = function(clip) {
    initFrame = frame;
    initReceived = true;

    trace("init");
    trace("loaded during onLoadInit: " + clip.loaded);
};

listener.onLoadError = function(clip, errorCode, httpStatus) {
    errorReceived = true;
    trace("error " + errorCode + " " + httpStatus);
};

loader.addListener(listener);
loader.loadClip("child.swf", target);

trace("loadClip returned");
stop();
