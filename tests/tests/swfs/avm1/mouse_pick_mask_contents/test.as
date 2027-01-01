var clicks = [
    [50, 50, "Mask clip with a mask in it, on content that the inner mask shows"],
    [120, 50, "Mask clip with a mask in it, on content that the inner mask hides"],
    [50, 120, "Mask clip with a mask in it, on the inner mask only"],
    [120, 120, "Mask clip with a mask in it, on neither"],
    [230, 50, "setMask with a clip that has a mask in it, on content that the inner mask shows"],
    [300, 50, "setMask with a clip that has a mask in it, on content that the inner mask hides"],
    [230, 120, "setMask with a clip that has a mask in it, on the inner mask only"],
    [300, 120, "setMask with a clip that has a mask in it, on neither"],
    [410, 50, "Mask clip with only a text field, on the field"],
    [50, 250, "Clip whose hitArea is a mask, on the mask"],
    [130, 250, "Clip whose hitArea is a mask, on the clip"],
    [50, 320, "Mask with a handler whose hitArea is another clip, on the mask"],
    [130, 320, "Mask with a handler whose hitArea is another clip, on that clip"],
    [300, 250, "Clip with a handler and a mask in it, on content that the mask hides"]
];

var RADIUS = 6;
var markers = _root.createEmptyMovieClip("markers", 1000);
markers.lineStyle(1, 0x000000);
for (var i = 0; i < clicks.length; i++) {
    var x = clicks[i][0];
    var y = clicks[i][1];
    markers.moveTo(x - RADIUS, y - RADIUS);
    markers.lineTo(x + RADIUS, y - RADIUS);
    markers.lineTo(x + RADIUS, y + RADIUS);
    markers.lineTo(x - RADIUS, y + RADIUS);
    markers.lineTo(x - RADIUS, y - RADIUS);
    markers.createTextField("number" + i, i, x + RADIUS, y - RADIUS - 14, 17, 18);
    markers["number" + i].selectable = false;
    markers["number" + i].text = i + 1;
}

// The index of the click whose square the mouse is in, or -1. The pixels next to
// the line don't count, since they can hit the line itself.
function clickUnderMouse() {
    for (var i = 0; i < clicks.length; i++) {
        if (Math.abs(_root._xmouse - clicks[i][0]) < RADIUS - 1 && Math.abs(_root._ymouse - clicks[i][1]) < RADIUS - 1) {
            return i;
        }
    }
    return -1;
}

function label(click) {
    return click == -1 ? "Outside the squares" : clicks[click][2];
}

function mark(mc, what) {
    mc.onPress = function() {
        _root.hit = what;
    };
}

var click = -1;
var hit = "nothing";
var listener = {};
listener.onMouseDown = function() {
    click = clickUnderMouse();
};
listener.onMouseUp = function() {
    trace(label(click) + ": " + hit + " got the press");
    hit = "nothing";
};
Mouse.addListener(listener);

mark(nested.grey, "the clip below");
mark(holder.grey, "the clip below");
mark(field.grey, "the clip below");
mark(area.grey, "the clip below");
mark(nested.blue, "the masked clip");
mark(holder.blue, "the masked clip");
holder.blue.setMask(holder.mask);
mark(field.blue, "the masked clip");
field.mask.createTextField("text", 1, 0, 0, 120, 120);
field.mask.text.text = "abc";
field.mask.text.selectable = false;
mark(area.clip, "the clip with the hitArea");
area.clip.hitArea = area.mask;
mark(area.mask2, "the mask");
area.mask2.hitArea = area.normal;
mark(handler.grey, "the clip below");
mark(handler.clip, "the clip with the handler");
