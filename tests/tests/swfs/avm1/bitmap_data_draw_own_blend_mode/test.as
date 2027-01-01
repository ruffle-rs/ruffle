// BitmapData.draw of a clip that has a blend mode of its own. Each line has the pixel under the
// clip's child and one beside it, as alpha, red, green and blue.
import flash.display.BitmapData;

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
    return [(color >> 24) & 0xFF, (color >> 16) & 0xFF, (color >> 8) & 0xFF, color & 0xFF].join(" ");
}

var modes = ["normal", "layer", "multiply", "add", "alpha", "erase"];
for (var i = 0; i < modes.length; i++) {
    var clip = _root.createEmptyMovieClip("clip", 1);
    clip.blendMode = modes[i];
    rect(clip, 0x4080C0, 75, 4);
    rect(clip.createEmptyMovieClip("child", 1), 0x102030, 50, 2);

    var result = new BitmapData(4, 2, true, 0xFFC08040);
    result.draw(clip);
    trace(modes[i] + ": " + pixel(result, 1) + ", beside: " + pixel(result, 3));
}
