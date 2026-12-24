// Tests which values the blendMode setter accepts and what the getter returns
// for them, on a MovieClip and on a Button.
//
// test.swf (from test.swfasm) places a Button with a 100x100 shape as `b`.
//
// Before assigning a tested value, each case first assigns a known value that
// differs from it, so that an ignored assignment can be told apart from one
// that sets the same value.

var mc = createEmptyMovieClip("mc", 10);
var targets = [["MovieClip", mc], ["Button", b]];

// Pairs of [label, value].
var values = [
    ["-1", -1],
    ["-0.5", -0.5],
    ["1.9", 1.9],
    ["14.9", 14.9],
    ["15.5", 15.5],
    ["255", 255],
    ["256", 256],
    ["257", 257],
    ["271", 271],
    ["-241", -241],
    ["2147483663", 2147483663],
    ["-2147483903", -2147483903],
    ["4294967311", 4294967311],
    ["4294967295", 4294967295],
    ["-4294967295", -4294967295],
    ["NaN", NaN],
    ["Infinity", Infinity],
    ["-Infinity", -Infinity],
    ["\"shader\"", "shader"],
    ["\"Shader\"", "Shader"],
    ["\"\"", ""],
    ["\" normal\"", " normal"],
    ["\"15\"", "15"],
    ["null", null],
    ["undefined", undefined],
    ["true", true]
];

// Strings are traced quoted, so that an empty one stands out.
function show(mode) {
    return typeof mode == "string" ? "\"" + mode + "\"" : String(mode);
}

for (var t = 0; t < targets.length; t++) {
    var name = targets[t][0];
    var o = targets[t][1];

    trace("// " + name + ".blendMode = 0..17");
    var r = [];
    for (var i = 0; i <= 17; i++) {
        o.blendMode = (i == 10) ? "layer" : "invert";
        o.blendMode = i;
        r.push(i + ":" + show(o.blendMode));
    }
    trace(r.join(" "));

    trace("// " + name + ".blendMode = value");
    for (var i = 0; i < values.length; i++) {
        o.blendMode = "invert";
        o.blendMode = values[i][1];
        trace(values[i][0] + ": " + show(o.blendMode));
    }

    trace("// " + name + ".blendMode = 15, then read back");
    o.blendMode = 15;
    var mode = o.blendMode;
    trace("read back: " + show(mode));
    o.blendMode = mode;
    trace("after assigning it back: " + show(o.blendMode));
    o.blendMode = "invert";
    o.blendMode = mode;
    trace("after invert, assigning it again: " + show(o.blendMode));
    trace("");
}
