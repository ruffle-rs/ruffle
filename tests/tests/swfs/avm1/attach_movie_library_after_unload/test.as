stop();

var host = this;

var emptyTarget = host.createEmptyMovieClip("emptyTarget", 1);
emptyTarget.unloadMovie();

var direct = emptyTarget.attachMovie("rootSymbol", "direct", 1);
trace("direct attachMovie succeeded: " + (direct != undefined));
trace("direct child exists: " + (emptyTarget.direct != undefined));

var duplicate = direct == undefined
    ? undefined
    : direct.duplicateMovieClip("directDuplicate", 2);
trace("duplicate exported clip after empty unload: " + (duplicate != undefined));

var emptyChild = emptyTarget.createEmptyMovieClip("emptyChild", 3);
var duplicateEmpty = emptyChild.duplicateMovieClip("duplicateEmpty", 4);
trace("duplicate empty child after empty unload: " + (duplicateEmpty != undefined));

var nested = duplicateEmpty.attachMovie("rootSymbol", "nested", 1);
trace("attach through duplicate empty child: " + (nested != undefined));

var loadedTarget = host.createEmptyMovieClip("loadedTarget", 5);
loadedTarget.loadMovie("loaded.swf");

var waitingForUnload = false;
var frame = 0;
host.onEnterFrame = function() {
    frame++;

    if (!waitingForUnload && loadedTarget.loadedReady == true) {
        trace("loaded movie ready: " + loadedTarget.loadedReady);
        loadedTarget.unloadMovie();
        waitingForUnload = true;
    } else if (waitingForUnload) {
        delete host.onEnterFrame;

        var loadedExport = loadedTarget.attachMovie("loadedSymbol", "loadedAfterUnload", 1);
        var rootExport = loadedTarget.attachMovie("rootSymbol", "rootAfterUnload", 2);
        trace("loaded SWF export after unload: " + (loadedExport != undefined));
        trace("root SWF export after unload: " + (rootExport != undefined));
    } else if (frame == 50) {
        trace("loaded movie timeout");
        delete host.onEnterFrame;
    }
};
