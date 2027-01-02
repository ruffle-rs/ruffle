stop();

var replacementUrl = _url.substring(
    0, _url.lastIndexOf("/") + 1
) + "replacement.swf";

MovieClip.prototype.onConstruct = function() {
    trace("unloaded root onConstruct");
};

trace("requesting root unload");
this.unloadMovie();

trace("requesting replacement load");
this.loadMovie(replacementUrl);
