// Tests which values BitmapData.draw accepts as its blendMode argument.
//
// Each case draws an opaque source onto an opaque destination of a different
// color, and traces the resulting pixel. The colors are chosen so that every
// blend mode gives a different result, and that its exact result is an
// integer in each channel.

import flash.display.BitmapData;
import flash.geom.Matrix;

var source = new BitmapData(2, 2, false, 0x5533FF);

function draw(mode, hasMode) {
    var dest = new BitmapData(2, 2, false, 0x995500);
    if (hasMode) {
        dest.draw(source, new Matrix(), null, mode);
    } else {
        dest.draw(source, new Matrix());
    }
    var pixel = dest.getPixel(0, 0).toString(16);
    dest.dispose();
    return pixel;
}

trace("no blendMode: " + draw(undefined, false));

trace("// blendMode = 0..17");
for (var i = 0; i <= 17; i++) {
    trace(i + ": " + draw(i, true));
}

trace("// blendMode = value");
// Pairs of [label, value].
var values = [
    ["-1", -1],
    ["1.9", 1.9],
    ["15.5", 15.5],
    ["257", 257],
    ["259", 259],
    ["271", 271],
    ["-241", -241],
    ["2147483651", 2147483651],
    ["-2147483901", -2147483901],
    ["4294967299", 4294967299],
    ["NaN", NaN],
    ["Infinity", Infinity],
    ["\"multiply\"", "multiply"],
    ["\"lAyEr\"", "lAyEr"],
    ["\"shader\"", "shader"],
    ["\"\"", ""],
    ["\"3\"", "3"],
    ["null", null],
    ["undefined", undefined],
    ["true", true],
    ["{}", {}]
];
for (var i = 0; i < values.length; i++) {
    trace(values[i][0] + ": " + draw(values[i][1], true));
}
