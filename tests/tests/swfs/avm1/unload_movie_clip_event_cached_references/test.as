stop();
trace("UNLOAD_REFERENCE_TEST_STARTED");

function makeTarget(target) {
    var child = target.createEmptyMovieClip("child", 1);
    var grandchild = child.createEmptyMovieClip("grandchild", 1);

    target.marker = "cached target value";
    target.savedTarget = target;
    target.savedChild = child;
    grandchild.marker = "cached nested value";
    child.savedGrandchild = grandchild;
}

var clipEventTarget = this.clipEventTarget;
var methodTarget = this.methodTarget;

makeTarget(clipEventTarget);
makeTarget(methodTarget);

methodTarget.onUnload = function() {
    var savedChild = this.savedChild;
    var hasSavedGrandchild = false;
    for (var propertyName in savedChild) {
        if (propertyName == "savedGrandchild") {
            hasSavedGrandchild = true;
        }
    }

    trace("method onUnload self marker="
        + this.savedTarget.marker);
    trace("method onUnload child exists="
        + (savedChild != undefined));
    trace("method onUnload child has savedGrandchild="
        + hasSavedGrandchild);
};

var frame = 0;

this.onEnterFrame = function() {
    frame++;

    if (frame == 2) {
        trace("unloading targets");
        clipEventTarget.unloadMovie();
        methodTarget.unloadMovie();
    }

    if (frame == 5) {
        trace("UNLOAD_CLIP_EVENT_REFERENCE_COMPLETE");
        delete this.onEnterFrame;
    }
};
