function traceTransform(label) {
    var transform = color.getTransform();

    trace(label);

    for (var name in transform) {
        trace("  " + name + ": " + transform[name] + ", own " + transform.hasOwnProperty(name));
    }
}

var clip = _root.createEmptyMovieClip("clip", 1);
var color = new Color(clip);

traceTransform("default");

color.setTransform({ aa: 25, ab: -4, ba: 50, bb: 3, ga: -75, gb: -2, ra: 125, rb: 1 });
traceTransform("setTransform");

color.setRGB(0x123456);
traceTransform("setRGB");

Object.prototype.addProperty("ra", function() {
    return "inherited";
}, function(value) {
    trace("ra setter: " + value);
});
traceTransform("inherited setter");

trace("Done");
