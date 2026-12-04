// Downloads a file twice with the same FileReference, starting with a click
// on the stage. The save dialog of the first download is cancelled, and the
// second one is saved. The test runner cancels the dialog for every file
// name except "debug-success.txt", and logs the requests.

var downloads = ["cancel.txt", "debug-success.txt"];
var current = -1;
var started = false;

var file = new flash.net.FileReference();
var listener = {};

function next() {
    current++;
    if (current < downloads.length) {
        trace("// download " + current + " as " + downloads[current]);
        var result = file.download("http://localhost:8000/download.txt", downloads[current]);
        trace("download() returned " + result);
    } else {
        trace("// done");
    }
}

_root.onMouseDown = function() {
    if (!started) {
        started = true;
        next();
    }
};

listener.onSelect = function(f) {
    trace("onSelect(" + f.name + ")");
};
listener.onCancel = function(f) {
    trace("onCancel(" + f.name + ")");
    trace("f == file: " + (f == file));
    next();
};
listener.onOpen = function(f) {
    trace("onOpen(" + f.name + ")");
};
listener.onProgress = function(f, loaded, total) {
    trace("onProgress(" + f.name + ", " + loaded + ", " + total + ")");
};
listener.onComplete = function(f) {
    trace("onComplete(" + f.name + ")");
    next();
};
listener.onHTTPError = function(f, status) {
    trace("onHTTPError(" + f.name + ", " + status + ")");
    next();
};
listener.onIOError = function(f) {
    trace("onIOError(" + f.name + ")");
    next();
};
file.addListener(listener);
