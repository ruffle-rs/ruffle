stop();

var host = this;
var parentClip = host.createEmptyMovieClip("parent", 1);
var child = parentClip.createEmptyMovieClip("child", 1);

child.helper = function() {
    return "helper result";
};
child.onUnload = function() {
    var result = this.helper();
    trace("nested child helper result: " + result);
    if (result == "helper result") {
        trace("NESTED_CHILD_HELPER_COMPLETE");
    } else {
        trace("NESTED_CHILD_HELPER_UNEXPECTED");
    }
};

parentClip.unloadMovie();
