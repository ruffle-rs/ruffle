var clicks = [
    [70, 80, "Plain mask, inside the mask over the masked clip"],
    [120, 80, "Plain mask, on the masked clip outside the mask"],
    [60, 130, "Plain mask, inside the mask with nothing masked under it"],
    [250, 90, "Mask with an onPress handler, inside the mask on the masked clip and a clip above"],
    [240, 140, "Mask with an onPress handler, inside the mask with nothing masked under it"],
    [415, 80, "Mask holding a button, on the button over the masked clip"],
    [405, 130, "Mask holding a button, on the button with nothing masked under it"],
    [45, 280, "Mask holding a clip with an onPress handler, on that clip over the masked clip"],
    [75, 280, "Mask holding a clip with an onPress handler, beside that clip over the masked clip"],
    [220, 260, "Mask holding a text field, on the field over the masked clip"],
    [440, 262, "Two masks with overlapping ranges, inside both on a clip in both ranges"],
    [490, 262, "Two masks with overlapping ranges, inside the second mask only on a clip in both ranges"],
    [490, 322, "Two masks with overlapping ranges, outside both on a clip in the second range only"]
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

handler.mask.onPress = function() {};
child.mask.child.onPress = function() {};
field.mask.createTextField("text", 5, 0, 0, 50, 40);
drag.startDrag(true);

var listener = {};
listener.onMouseUp = function() {
    trace(label(clickUnderMouse()) + ": _droptarget is " + drag._droptarget);
};
Mouse.addListener(listener);
