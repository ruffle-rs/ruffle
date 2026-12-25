var clicks = [
    [50, 50, "Clip with a handler and masks in it, on content that its mask shows"],
    [50, 120, "Clip with a handler and masks in it, on its mask only"],
    [120, 120, "Clip with a handler and masks in it, on a button used as a mask"],
    [230, 50, "Clip with a handler and a button whose hit area is bigger than its picture, on the picture"],
    [290, 50, "Clip with a handler and a button whose hit area is bigger than its picture, on the rest of the hit area"]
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

mark(handler.grey, "the clip below");
mark(button.grey, "the clip below");
mark(handler.clip, "the clip with the handler");
mark(button.clip, "the clip with the handler");
