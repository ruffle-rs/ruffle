trace("MovieClipLoader unload/failure ordering test started");

var terminalCount = 0;
var initCount = 0;
var goodProgress = 0;
var goodComplete = 0;
var goodError = 0;
var unknownProgress = 0;
var unknownComplete = 0;
var unknownError = 0;
var missingProgress = 0;
var missingComplete = 0;
var missingError = 0;
var controlProgress = 0;
var controlComplete = 0;
var controlError = 0;
var finished = false;

function checkFinished() {
    if (!finished && terminalCount == 4 && initCount == 3) {
        finished = true;
        trace("summary valid progress=" + goodProgress
            + " complete=" + goodComplete + " error=" + goodError);
        trace("summary unknown progress=" + unknownProgress
            + " complete=" + unknownComplete + " error=" + unknownError);
        trace("summary missing progress=" + missingProgress
            + " complete=" + missingComplete + " error=" + missingError);
        trace("summary control progress=" + controlProgress
            + " complete=" + controlComplete + " error=" + controlError);
        trace("MOVIECLIPLOADER_PROGRESS_FAILURE_ORDER_COMPLETE");
    }
}

var goodTarget = this.createEmptyMovieClip("goodTarget", 1);
var unknownTarget = this.createEmptyMovieClip("unknownTarget", 2);
var missingTarget = this.createEmptyMovieClip("missingTarget", 3);
var controlTarget = this.createEmptyMovieClip("controlTarget", 4);

var goodLoader = new MovieClipLoader();
var goodListener = {};
goodListener.onLoadStart = function(clip) {
    trace("valid onLoadStart");
};
goodListener.onLoadProgress = function(clip, loaded, total) {
    goodProgress++;
    trace("valid onLoadProgress " + loaded + "/" + total);
    clip.unloadMovie();
    trace("valid unloadMovie returned from progress");
};
goodListener.onLoadComplete = function(clip, status) {
    goodComplete++;
    terminalCount++;
    trace("valid onLoadComplete " + status);
    checkFinished();
};
goodListener.onLoadInit = function(clip) {
    initCount++;
    trace("valid onLoadInit");
    checkFinished();
};
goodListener.onLoadError = function(clip, code, status) {
    goodError++;
    terminalCount++;
    trace("valid onLoadError " + code + " " + status);
    checkFinished();
};
goodLoader.addListener(goodListener);
goodLoader.loadClip("child.swf", goodTarget);

var unknownLoader = new MovieClipLoader();
var unknownListener = {};
unknownListener.onLoadStart = function(clip) {
    trace("unknown onLoadStart");
};
unknownListener.onLoadProgress = function(clip, loaded, total) {
    unknownProgress++;
    trace("unknown onLoadProgress " + loaded + "/" + total);
    clip.unloadMovie();
    trace("unknown unloadMovie returned from progress");
};
unknownListener.onLoadComplete = function(clip, status) {
    unknownComplete++;
    terminalCount++;
    trace("unknown onLoadComplete " + status);
    checkFinished();
};
unknownListener.onLoadInit = function(clip) {
    initCount++;
    trace("unknown onLoadInit");
    checkFinished();
};
unknownListener.onLoadError = function(clip, code, status) {
    unknownError++;
    terminalCount++;
    trace("unknown onLoadError " + code + " " + status);
    checkFinished();
};
unknownLoader.addListener(unknownListener);
unknownLoader.loadClip("bad.swf", unknownTarget);

var missingLoader = new MovieClipLoader();
var missingListener = {};
missingListener.onLoadStart = function(clip) {
    trace("missing onLoadStart");
};
missingListener.onLoadProgress = function(clip, loaded, total) {
    missingProgress++;
    trace("missing onLoadProgress " + loaded + "/" + total);
};
missingListener.onLoadComplete = function(clip, status) {
    missingComplete++;
    terminalCount++;
    trace("missing onLoadComplete " + status);
    checkFinished();
};
missingListener.onLoadInit = function(clip) {
    initCount++;
    trace("missing onLoadInit");
    checkFinished();
};
missingListener.onLoadError = function(clip, code, status) {
    missingError++;
    terminalCount++;
    trace("missing onLoadError " + code + " " + status);
    clip.unloadMovie();
    trace("missing unloadMovie returned from error");
    checkFinished();
};
missingLoader.addListener(missingListener);
missingLoader.loadClip("missing.swf", missingTarget);

var controlLoader = new MovieClipLoader();
var controlListener = {};
controlListener.onLoadStart = function(clip) {
    trace("control onLoadStart");
};
controlListener.onLoadProgress = function(clip, loaded, total) {
    controlProgress++;
    trace("control onLoadProgress " + loaded + "/" + total);
};
controlListener.onLoadComplete = function(clip, status) {
    controlComplete++;
    terminalCount++;
    trace("control onLoadComplete " + status);
    checkFinished();
};
controlListener.onLoadInit = function(clip) {
    initCount++;
    trace("control onLoadInit");
    checkFinished();
};
controlListener.onLoadError = function(clip, code, status) {
    controlError++;
    terminalCount++;
    trace("control onLoadError " + code + " " + status);
    checkFinished();
};
controlLoader.addListener(controlListener);
controlLoader.loadClip("child.swf", controlTarget);
