// A clip with children that overlap and a clip that draws both itself, with an alpha of 50.
// Each line has a pixel of the first rectangle and one where they overlap, as alpha, red, green
// and blue.
import flash.display.BitmapData;

function rect(clip, color, x) {
    clip.beginFill(color);
    clip.moveTo(x, 0);
    clip.lineTo(x + 4, 0);
    clip.lineTo(x + 4, 2);
    clip.lineTo(x, 2);
    clip.lineTo(x, 0);
    clip.endFill();
}

function pixel(data, x) {
    var color = data.getPixel32(x, 1);
    return [(color >> 24) & 0xFF, (color >> 16) & 0xFF, (color >> 8) & 0xFF, color & 0xFF].join(" ");
}

var modes = ["normal", "layer", "multiply"];
for (var i = 0; i < 6; i++) {
    var hasChildren = i % 2 == 0;
    var holder = _root.createEmptyMovieClip("holder", 1);
    var clip = holder.createEmptyMovieClip("clip", 1);
    rect(hasChildren ? clip.createEmptyMovieClip("below", 1) : clip, 0x800000, 0);
    rect(hasChildren ? clip.createEmptyMovieClip("above", 2) : clip, 0x000080, 2);
    clip.blendMode = modes[i >> 1];
    clip._alpha = 50;

    var result = new BitmapData(6, 2, true, 0xFF4080C0);
    result.draw(holder);
    trace(clip.blendMode + (hasChildren ? ", children: " : ", no children: ") + pixel(result, 1) + ", overlap: " + pixel(result, 3));
}
