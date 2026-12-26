// The height of a horizontal line shows how thick its stroke is.
var thicknesses = [-1, 0, 0.5, 0.99, 1, 1.5, 1.75, 1.99, 2, 2.5, 3.7, 4.5, 10.2, 254.99, 255, 300, "3.7"];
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

// Strokes drawn four times as large and without smoothing so that their edges fall on
// whole pixels. Thicknesses below 1 are left out: those are hairlines, which are always
// a pixel wide.
_quality = "LOW";
var strokes = _root.createEmptyMovieClip("strokes", 1);
strokes._xscale = 400;
strokes._yscale = 400;
var y = 3;
thicknesses = [1, 1.5, 1.75, 2, 2.5, 3.7, 4.5, 10.2];
i = 0;
while (i < thicknesses.length) {
    y += Math.ceil(thicknesses[i] / 2);
    strokes.lineStyle(thicknesses[i], 0, 100, false, "normal", "none");
    strokes.moveTo(5, y);
    strokes.lineTo(45, y);
    y += Math.ceil(thicknesses[i] / 2) + 3;
    i++;
}
