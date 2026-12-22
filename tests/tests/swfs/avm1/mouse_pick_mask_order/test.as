var clicks = [
    [70, 90, "Mask with a handler and a clip above its range, inside the mask on the clip above"],
    [140, 90, "Mask with a handler and a clip above its range, on the clip above outside the mask"],
    [250, 70, "Two masks with handlers, inside both"],
    [425, 80, "Inner mask with a handler inside an outer mask's range, inside both masks over the clip they mask"],
    [445, 80, "Inner mask with a handler inside an outer mask's range, on the masked clip outside the inner mask"],
    [425, 125, "Inner mask with a handler inside an outer mask's range, inside both masks with nothing masked under them"],
    [70, 290, "Mask with a handler inside a lower clip, a sibling clip above the lower clip, on both"],
    [270, 280, "Two masks with handlers and a clip between their ranges, inside both on the clip"],
    [420, 260, "Three masks with handlers, inside all three"],
    [455, 295, "Three masks with handlers, inside the middle and top masks"],
    [500, 340, "Three masks with handlers, inside the top mask only"]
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

mark(above.grey, "the clip below");
mark(above.mask, "the mask");
mark(above.blue, "the masked clip");
mark(above.above, "the clip above");
mark(two.grey, "the clip below");
mark(two.lower, "the lower mask");
mark(two.blueA, "the clip under the lower mask");
mark(two.upper, "the upper mask");
mark(two.blueB, "the clip under the upper mask");
mark(nested.grey, "the clip below");
mark(nested.inner, "the inner mask");
mark(nested.blue, "the masked clip");
mark(parent.grey, "the clip below");
mark(parent.lower.mask, "the mask in the lower clip");
mark(parent.lower.blue, "the masked clip in the lower clip");
mark(parent.above, "the clip above the lower clip");
mark(between.grey, "the clip below");
mark(between.lower, "the lower mask");
mark(between.clip, "the clip between the ranges");
mark(between.upper, "the upper mask");
mark(three.grey, "the clip below");
mark(three.low, "the lowest mask");
mark(three.mid, "the middle mask");
mark(three.top, "the top mask");
