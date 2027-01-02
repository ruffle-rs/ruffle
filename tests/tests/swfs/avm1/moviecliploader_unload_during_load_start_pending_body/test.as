trace("moviecliploader onLoadStart unload with pending response body");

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

        if (targetUnloaded && completeReceived && initReceived
            && !errorReceived && progressCount > 0) {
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
    trace("progress " + progressCount);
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
loader.loadClip("http://127.0.0.1:8765/child.swf?debug-body-delay-ms=5000", target);

trace("loadClip returned");
stop();