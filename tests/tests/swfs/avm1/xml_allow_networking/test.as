function arg(name, value) {
    return { toString: function() {
        trace("toString: " + name);
        return value;
    }};
}

function observe(xml, name) {
    xml.addProperty("loaded", nullGetter, function(value) { trace(name + ".loaded = " + value); });
    xml.addProperty("_bytesLoaded", nullGetter, function(value) { trace(name + "._bytesLoaded = " + value); });
    xml.addProperty("_bytesTotal", nullGetter, function(value) { trace(name + "._bytesTotal = " + value); });
}

function nullGetter() {}

var xml = new XML("<probe/>");
var target = new XML();
observe(xml, "source");
observe(target, "target");
xml.toString = function() { trace("serialize"); return "<custom/>"; };
xml.addProperty("contentType", function() { trace("contentType"); return "text/xml"; }, null);

trace("#load");
trace(xml.load(arg("url", "load.txt")));
trace("#send");
trace(xml.send(arg("url", "send.txt"), arg("window", "_blank")));
trace("#sendAndLoad");
trace(xml.sendAndLoad(arg("url", "send-and-load.txt"), target));
trace("#invalid target");
trace(xml.sendAndLoad(arg("url", "invalid.txt"), null));
trace("#missing URL");
trace(xml.load());
trace(xml.send());
trace(xml.sendAndLoad());
trace("END");
