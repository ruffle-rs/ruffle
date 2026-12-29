var xml = new XML("<original/>");
xml.toString = function() {
    trace("serialize");
    return "<probe/>";
};
xml.addProperty("contentType", function() {
    trace("contentType");
    return "text/xml";
}, null);

function check(name, target) {
    trace("# " + name);
    // Make a reset to undefined observable.
    target._bytesTotal = 42;
    trace("sendAndLoad() = " + xml.sendAndLoad(name + ".txt", target));
    trace(name + ".loaded = " + target.loaded);
    trace(name + "._bytesLoaded = " + target._bytesLoaded);
    trace(name + "._bytesTotal = " + target._bytesTotal);
}

check("MovieClip", _root.createEmptyMovieClip("clip", 1));
check("TextField", _root.createTextField("field", 2, 0, 0, 100, 20));
check("Object", {});
