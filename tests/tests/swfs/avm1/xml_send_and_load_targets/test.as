// Display objects only get an onData handler, so that the output doesn't
// depend on their own load events.
function watchData(name, target) {
    target.onData = function(src) {
        trace(name + ": onData(" + src + ")");
    };
    return target;
}

function watch(name, target) {
    target.onLoad = function(success) {
        trace(name + ": onLoad(" + success + "), loaded = " + this.loaded);
    };
    target.onData = function(src) {
        trace(name + ": onData(" + src + ")");
        if (this instanceof XML) {
            this.parseXML(src);
            this.loaded = true;
            this.onLoad(true);
        }
    };
    return target;
}

var source = new XML("<request/>");

var targets = [
    {name: "XML", target: watch("XML", new XML())},
    {name: "clip", target: watchData("clip", _root.createEmptyMovieClip("clip", 1))},
    {name: "TextField", target: watchData("TextField", _root.createTextField("field", 2, 0, 0, 100, 20))},
    {name: "Object", target: watch("Object", {})},
    {name: "LoadVars", target: watch("LoadVars", new LoadVars())},
    {name: "Array", target: watch("Array", [])},
    {name: "Function", target: watch("Function", function() {})},
    {name: "string", target: "text"},
    {name: "number", target: 5},
    {name: "undefined", target: undefined},
    {name: "null", target: null}
];

for (var i = 0; i < targets.length; i++) {
    trace(targets[i].name + ": returned " + source.sendAndLoad("data.xml", targets[i].target));
}

trace("no target: returned " + source.sendAndLoad("data.xml"));
trace("no arguments: returned " + source.sendAndLoad());
trace("null URL: returned " + source.sendAndLoad(null, watch("null URL", new XML())));
trace("undefined URL: returned " + source.sendAndLoad(undefined, watch("undefined URL", new XML())));

var vars = new LoadVars();
vars.sendAndLoad = XML.prototype.sendAndLoad;
trace("LoadVars as this: returned " + vars.sendAndLoad("data.xml", watch("LoadVars as this", new XML())));

var plain = {sendAndLoad: XML.prototype.sendAndLoad};
trace("Object as this: returned " + plain.sendAndLoad("data.xml", watch("Object as this", new XML())));

// Shows when the URL and `this` are converted to strings.
var loggingUrl = {toString: function() {
    trace("URL converted");
    return "data.xml";
}};
var loggingThis = {
    sendAndLoad: XML.prototype.sendAndLoad,
    toString: function() {
        trace("this converted");
        return "logging";
    }
};

trace("logging URL, XML target: returned " + source.sendAndLoad(loggingUrl, watch("logging URL", new XML())));
trace("logging URL, number target: returned " + source.sendAndLoad(loggingUrl, 5));
trace("logging this, XML target: returned " + loggingThis.sendAndLoad(loggingUrl, watch("logging this", new XML())));
trace("logging this, number target: returned " + loggingThis.sendAndLoad(loggingUrl, 5));

// A real XML object whose toString is overridden.
var loggingXml = new XML("<request/>");
loggingXml.toString = function() {
    trace("XML converted");
    return "<logging/>";
};

trace("logging XML, XML target: returned " + loggingXml.sendAndLoad(loggingUrl, watch("logging XML", new XML())));
trace("logging XML, number target: returned " + loggingXml.sendAndLoad(loggingUrl, 5));

// Shows whether a display object as `this` is converted.
function logConversion() {
    trace("display object converted");
    return "logging";
}

clip.sendAndLoad = XML.prototype.sendAndLoad;
clip.toString = logConversion;
trace("clip as this: returned " + clip.sendAndLoad(loggingUrl, watch("clip as this", new XML())));

field.sendAndLoad = XML.prototype.sendAndLoad;
field.toString = logConversion;
trace("TextField as this: returned " + field.sendAndLoad(loggingUrl, watch("TextField as this", new XML())));

// Shows which objects get the load properties.
function showLoadProperties(name, object) {
    trace(name + ": loaded " + object.hasOwnProperty("loaded") + " " + object.loaded
        + ", _bytesLoaded " + object.hasOwnProperty("_bytesLoaded") + " " + object._bytesLoaded
        + ", _bytesTotal " + object.hasOwnProperty("_bytesTotal") + " " + object._bytesTotal);
}

var sender = new XML("<request/>");
var target = {};
sender.sendAndLoad("data.xml", target);
showLoadProperties("sender", sender);
showLoadProperties("target", target);

// Shows the order in which the load properties are reset.
function logChange(property, oldValue, newValue) {
    trace("reset " + property + " from " + oldValue + " to " + newValue);
    return newValue;
}

var watched = {loaded: "old", _bytesLoaded: "old", _bytesTotal: "old"};
watched.watch("loaded", logChange);
watched.watch("_bytesLoaded", logChange);
watched.watch("_bytesTotal", logChange);
trace("watched target: returned " + sender.sendAndLoad("data.xml", watched));

// Keeps the changes made when the data arrives out of the output.
watched.unwatch("loaded");
watched.unwatch("_bytesLoaded");
watched.unwatch("_bytesTotal");

var frames = 0;
_root.onEnterFrame = function() {
    frames++;
    if (frames == 8) {
        trace("Done");
        delete _root.onEnterFrame;
    }
};
