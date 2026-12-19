// Passes clip references to setMask and draws the masked clip to check
// which clip masks it. The mask candidates cover the left or the right
// half of a red square; pixels are read in both halves. The references
// point to removed clips, or to a clip whose name also belongs to a
// newer clip at a lower depth.

var holder = _root.createEmptyMovieClip("holder", _root.getNextHighestDepth());
var bmp = new flash.display.BitmapData(100, 100, false, 0xffffff);

function rect(clip, x, w, color) {
    clip.beginFill(color);
    clip.moveTo(x, 0);
    clip.lineTo(x + w, 0);
    clip.lineTo(x + w, 100);
    clip.lineTo(x, 100);
    clip.lineTo(x, 0);
    clip.endFill();
}

function makeContent() {
    var content = holder.createEmptyMovieClip("content", 1);
    rect(content, 0, 100, 0xff0000);

    return content;
}

function makeMask(x) {
    return makeMaskAt(x, 2);
}

function makeMaskAt(x, depth) {
    var m = holder.createEmptyMovieClip("m", depth);
    rect(m, x, 50, 0x0000ff);

    return m;
}

function report(label, result) {
    bmp.fillRect(bmp.rectangle, 0xffffff);
    bmp.draw(holder);
    var left = bmp.getPixel(25, 50).toString(16);
    var right = bmp.getPixel(75, 50).toString(16);
    trace(label + ": setMask=" + result + " left=" + left + " right=" + right);
}

var content = makeContent();
var ref = makeMask(0);
report("live left mask", content.setMask(ref));

content = makeContent();
ref = makeMask(0);
ref.removeMovieClip();
makeMask(50);
report("removed left mask, new right mask at its path", content.setMask(ref));

content = makeContent();
ref = makeMask(0);
ref.removeMovieClip();
report("removed mask, nothing at its path", content.setMask(ref));

content = makeContent();
ref = makeMaskAt(0, 3);
makeMaskAt(50, 2);
report("left mask, newer right clip with its name at a lower depth", content.setMask(ref));

trace("Done");
