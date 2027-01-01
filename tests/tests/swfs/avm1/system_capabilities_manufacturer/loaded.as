// Loaded into a clip of the root, which has a different SWF version, then into
// another level, and finally in place of the root.

var url = "loaded.swf" + this.getSWFVersion() + ".swf";

// Skips the name of the operating system, as it depends on the platform.
function getVendor() {
    var manufacturer = System.capabilities.manufacturer;
    return manufacturer.substring(0, manufacturer.indexOf(" "));
}

function getServerVendor() {
    var string = System.capabilities.serverString;
    return "M=Macromedia " + (string.indexOf("&M=Macromedia") >= 0) + ", M=Adobe " + (string.indexOf("&M=Adobe") >= 0);
}

var place = "root";
if (_parent != undefined) {
    place = "clip";
} else if (this == _level1) {
    place = "_level1";
}

trace("// " + place + ", SWF " + this.getSWFVersion());
trace("manufacturer: " + getVendor());
trace("serverString: " + getServerVendor());

if (_parent != undefined) {
    trace("inherited from the parent's object: " + _parent.inheriting.manufacturer.split(" ")[0]);
    trace("parent's function: " + _parent.getVendor());
    trace("parent's function on this clip: " + _parent.getVendor.call(this));
    trace("serverString using the parent's function: " + _parent.getServerVendor());

    // Run code of this SWF from the parent.
    _parent.loadedGetVendor = getVendor;
    _parent.loadedURL = url;
    _parent.onEnterFrame = function() {
        delete this.onEnterFrame;
        trace("// next frame of the parent");
        trace("loaded SWF's function: " + this.loadedGetVendor());
        trace("own function: " + this.getVendor());
        loadMovieNum(this.loadedURL, 1);
    };
} else if (place == "_level1") {
    trace("function of _level0: " + _level0.getVendor());
    loadMovieNum(url, 0);
}
