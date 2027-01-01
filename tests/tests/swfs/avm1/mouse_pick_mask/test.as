var clicks = [
    [70, 80, "Mask with an on(press) handler, inside the mask over the masked clip"],
    [120, 80, "Mask with an on(press) handler, on the masked clip outside the mask"],
    [60, 130, "Mask with an on(press) handler, inside the mask with nothing masked under it"],
    [225, 80, "Mask holding a button, on the button over the masked clip"],
    [255, 80, "Mask holding a button, beside the button over the masked clip"],
    [300, 80, "Mask holding a button, on the masked clip outside the mask"],
    [225, 130, "Mask holding a button, on the button with nothing masked under it"],
    [430, 80, "Invisible mask with an onPress handler, inside the mask over the masked clip"],
    [480, 80, "Invisible mask with an onPress handler, on the masked clip outside the mask"],
    [420, 130, "Invisible mask with an onPress handler, inside the mask with nothing masked under it"],
    [240, 320, "Mask with an invisible child, on that child over the masked clip"],
    [50, 260, "Mask holding an input text field, on the field over the masked clip"],
    [50, 240, "Mask holding an input text field, on the field with nothing masked under it"]
];
var FIRST_FIELD_CLICK = 11;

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
    var line = label(click) + ": " + hit + " got the press";
    if (click >= FIRST_FIELD_CLICK) {
        line += ", focus is " + Selection.getFocus();
    }
    trace(line);
    hit = "nothing";
};
Mouse.addListener(listener);

// The mask of "handler" has an on(press) clip action.
mark(handler.grey, "the clip below");
mark(handler.blue, "the masked clip");
mark(button.grey, "the clip below");
mark(button.blue, "the masked clip");
mark(button.mask.btn, "the button in the mask");
mark(invisible.grey, "the clip below");
mark(invisible.mask, "the mask");
mark(invisible.blue, "the masked clip");
invisible.mask._visible = false;
mark(child.grey, "the clip below");
mark(child.blue, "the masked clip");
child.mask.hidden._visible = false;
mark(field.grey, "the clip below");
mark(field.blue, "the masked clip");
field.mask.createTextField("text", 5, 0, 0, 50, 40);
field.mask.text.type = "input";
field.mask.text.text = "abc";
