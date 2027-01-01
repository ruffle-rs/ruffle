// Reads the vendor from System.capabilities.manufacturer in SWFs of different
// versions. A SWF 8 loads a SWF 9 and the other way around, and both read it
// using their own code and using a function of the other SWF.

var version = this.getSWFVersion();

// Skips the name of the operating system, as it depends on the platform.
function getVendor() {
    var manufacturer = System.capabilities.manufacturer;
    return manufacturer.substring(0, manufacturer.indexOf(" "));
}

function getServerVendor() {
    var string = System.capabilities.serverString;
    return "M=Macromedia " + (string.indexOf("&M=Macromedia") >= 0) + ", M=Adobe " + (string.indexOf("&M=Adobe") >= 0);
}

// Runs the getter with another object as `this`.
var inheriting = {};
inheriting.__proto__ = System.capabilities;

trace("// root, SWF " + version);
trace("manufacturer: " + getVendor());
trace("inherited: " + inheriting.manufacturer.split(" ")[0]);
trace("serverString: " + getServerVendor());

this.createEmptyMovieClip("clip", 1);
clip.loadMovie(version == 8 ? "loaded.swf9.swf" : "loaded.swf8.swf");
