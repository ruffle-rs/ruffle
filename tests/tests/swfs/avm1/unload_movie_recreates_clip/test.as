MovieClip.prototype.onConstruct = function() {
    trace("onConstruct: " + this._name);
    if (this._name == "target") {
        trace(
            "onConstruct state: " +
            this.customProperty + "," +
            this._lockroot + "," +
            (this.onRelease != undefined) + "," +
            this._x + "," +
            this._y
        );
    }
};

var target = createEmptyMovieClip("target", 1);
target.customProperty = "custom";
target._lockroot = true;
target.onRelease = function() {};
target._x = 123;
target._y = 45;
target.getSWFVersion = function() {
    return "modified";
};

trace(
    "before unload state: " +
    target.customProperty + "," +
    target._lockroot + "," +
    (target.onRelease != undefined) + "," +
    target._x + "," +
    target._y
);
trace("before unload method: " + target.getSWFVersion());

target.unloadMovie();

trace(
    "immediate after unload state: " +
    target.customProperty + "," +
    target._lockroot + "," +
    (target.onRelease != undefined) + "," +
    target._x + "," +
    target._y
);
trace("immediate after unload method: " + target.getSWFVersion());

var frames = 0;
this.onEnterFrame = function() {
    frames++;
    if (frames == 2) {
        trace(
            "after unload state: " +
            target.customProperty + "," +
            target._lockroot + "," +
            (target.onRelease != undefined) + "," +
            target._x + "," +
            target._y
        );
        trace("after unload method: " + target.getSWFVersion());
        delete this.onEnterFrame;
        stop();
    }
};
