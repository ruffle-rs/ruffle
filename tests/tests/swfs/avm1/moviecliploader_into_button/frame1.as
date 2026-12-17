function describe(label) {
    trace(label + ": typeof btn " + typeof(_root.btn) + ", btn._width " + _root.btn._width + ", btn._height " + _root.btn._height);
}

var listener = {};
listener.onLoadStart = function(target) {
    trace("onLoadStart: " + typeof(target));
};
listener.onLoadProgress = function(target, loaded, total) {
    trace("onLoadProgress: " + typeof(target) + " " + loaded + "/" + total);
};
listener.onLoadComplete = function(target, status) {
    trace("onLoadComplete: " + typeof(target) + " " + status);
};
listener.onLoadInit = function(target) {
    trace("onLoadInit: " + typeof(target));
};
listener.onLoadError = function(target, error) {
    trace("onLoadError: " + typeof(target) + " " + error);
};

var loader = new MovieClipLoader();
loader.addListener(listener);

describe("before loadClip");
trace("loadClip: " + loader.loadClip("child.swf", _root.btn));
describe("after loadClip");

var frames = 0;
_root.onEnterFrame = function() {
    frames = frames + 1;
    if (frames == 10) {
        describe("10 frames later");
        delete _root.onEnterFrame;
        trace("Done");
    }
};
