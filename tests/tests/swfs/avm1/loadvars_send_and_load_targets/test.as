function watch(name, target) {
    target.onData = function(src) {
        trace(name + ": onData(" + src + ")");
    };
    return target;
}

var source = new LoadVars();
source.value = "sent";

var targets = [
    {name: "LoadVars", target: watch("LoadVars", new LoadVars())},
    {name: "XML", target: watch("XML", new XML())},
    {name: "Object", target: watch("Object", {})},
    {name: "Array", target: watch("Array", [])},
    {name: "clip", target: watch("clip", _root.createEmptyMovieClip("clip", 1))},
    {name: "TextField", target: watch("TextField", _root.createTextField("field", 2, 0, 0, 100, 20))},
    {name: "string", target: "text"},
    {name: "number", target: 5},
    {name: "undefined", target: undefined},
    {name: "null", target: null}
];

for (var i = 0; i < targets.length; i++) {
    trace(targets[i].name + ": returned " + source.sendAndLoad("data.txt", targets[i].target));
}

trace("no target: returned " + source.sendAndLoad("data.txt"));
trace("no arguments: returned " + source.sendAndLoad());
trace("null URL: returned " + source.sendAndLoad(null, watch("null URL", new LoadVars())));
trace("undefined URL: returned " + source.sendAndLoad(undefined, watch("undefined URL", new LoadVars())));
trace("GET: returned " + source.sendAndLoad("data.txt", watch("GET", new LoadVars()), "GET"));

var xml = new XML("<request/>");
xml.sendAndLoad = LoadVars.prototype.sendAndLoad;
trace("XML as this: returned " + xml.sendAndLoad("data.txt", watch("XML as this", new LoadVars())));

var plain = {sendAndLoad: LoadVars.prototype.sendAndLoad};
trace("Object as this: returned " + plain.sendAndLoad("data.txt", watch("Object as this", new LoadVars())));

// Shows when the URL and the method are converted to strings.
var loggingUrl = {toString: function() {
    trace("URL converted");
    return "data.txt";
}};
var loggingMethod = {toString: function() {
    trace("method converted");
    return "POST";
}};

trace("logging URL, LoadVars target: returned " + source.sendAndLoad(loggingUrl, watch("logging URL", new LoadVars()), loggingMethod));
trace("logging URL, number target: returned " + source.sendAndLoad(loggingUrl, 5, loggingMethod));
trace("logging URL, clip target: returned " + source.sendAndLoad(loggingUrl, _root.clip, loggingMethod));

// Shows whether `this` is converted to a string and whether its properties
// are read directly.
var loggingThis = new LoadVars();
loggingThis.addProperty("value", function() {
    trace("value read");
    return "sent";
}, null);
loggingThis.toString = function() {
    trace("this converted");
    return "value=logging";
};

trace("logging this, LoadVars target: returned " + loggingThis.sendAndLoad(loggingUrl, watch("logging this", new LoadVars()), loggingMethod));
trace("logging this, number target: returned " + loggingThis.sendAndLoad(loggingUrl, 5, loggingMethod));

// Shows whether a display object as `this` is converted.
function logConversion() {
    trace("display object converted");
    return "logging";
}

clip.sendAndLoad = LoadVars.prototype.sendAndLoad;
clip.toString = logConversion;
trace("clip as this: returned " + clip.sendAndLoad(loggingUrl, watch("clip as this", new LoadVars()), loggingMethod));

field.sendAndLoad = LoadVars.prototype.sendAndLoad;
field.toString = logConversion;
trace("TextField as this: returned " + field.sendAndLoad(loggingUrl, watch("TextField as this", new LoadVars()), loggingMethod));

var frames = 0;
_root.onEnterFrame = function() {
    frames++;
    if (frames == 8) {
        trace("Done");
        delete _root.onEnterFrame;
    }
};
