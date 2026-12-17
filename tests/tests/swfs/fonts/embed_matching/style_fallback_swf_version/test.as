// Loads swf8.swf and then swf9.swf, which differ only in their SWF version.
// Each runs styles.as (see there) and calls childDone() when it's finished.

var children = ["swf8.swf", "swf9.swf"];
var nextChild = 0;

function loadNextChild() {
    if (nextChild >= children.length) {
        trace("Done");
        return;
    }

    var name = children[nextChild];
    var depth = _root.getNextHighestDepth();
    var clip = _root.createEmptyMovieClip("child" + depth, depth);
    trace("Loading " + name);
    clip.loadMovie(name);
    nextChild++;
}

function childDone() {
    loadNextChild();
}

loadNextChild();
