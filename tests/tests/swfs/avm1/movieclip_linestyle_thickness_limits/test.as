// The height of a horizontal line shows how thick its stroke is.
var thicknesses = [2147483648, 4294967301, Infinity, undefined];
var i = 0;
while (i < thicknesses.length) {
    var line = _root.createEmptyMovieClip("line", 1);
    line.lineStyle(thicknesses[i]);
    line.moveTo(10, 10);
    line.lineTo(50, 10);
    trace(typeof(thicknesses[i]) + " " + thicknesses[i] + ": height " + line._height);
    line.removeMovieClip();
    i++;
}
