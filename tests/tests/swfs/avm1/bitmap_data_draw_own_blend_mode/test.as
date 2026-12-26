// BitmapData.draw of a clip that has a blend mode of its own, with and without
// a blend mode as an argument. Each line has the pixel under the clip's child
// and one beside it, as alpha, red, green and blue.
import flash.display.BitmapData;
import flash.geom.Matrix;

function rect(clip, color, alpha, width) {
    clip.beginFill(color, alpha);
    clip.moveTo(0, 0);
    clip.lineTo(width, 0);
    clip.lineTo(width, 2);
    clip.lineTo(0, 2);
    clip.lineTo(0, 0);
    clip.endFill();
}

function pixel(data, x) {
    var color = data.getPixel32(x, 1);
    var alpha = (color >> 24) & 0xFF;
    return alpha + " " + ((color >> 16) & 0xFF) + " " + ((color >> 8) & 0xFF) + " " + (color & 0xFF);
}

function run(own, childMode, argument) {
    var clip = _root.createEmptyMovieClip("clip", 1);
    clip.blendMode = own;
    rect(clip, 0x4080C0, 75, 4);
    var child = clip.createEmptyMovieClip("child", 1);
    child.blendMode = childMode;
    rect(child, 0x102030, 50, 2);

    var result = new BitmapData(4, 2, true, 0xFFC08040);
    result.draw(clip, new Matrix(), null, argument);
    trace(own + " with a child in " + childMode + ", drawn with " + argument + ": " + pixel(result, 1) + ", beside: " + pixel(result, 3));
}

var modes = ["normal", "layer", "multiply", "add", "alpha", "erase"];
for (var i = 0; i < modes.length; i++) {
    run(modes[i], "normal", null);
    for (var j = 0; j < modes.length; j++) {
        run(modes[i], "normal", modes[j]);
    }
    run(modes[i], "alpha", null);
    run(modes[i], "erase", null);
}
