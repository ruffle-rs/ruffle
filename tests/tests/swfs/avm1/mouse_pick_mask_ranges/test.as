var clicks = [
    [80, 62, "Overlap: both masks, clip in both ranges"],
    [130, 62, "Overlap: second mask only, clip in both ranges"],
    [130, 100, "Overlap: second mask only, clip in the second range only"],
    [130, 122, "Overlap: outside both masks, clip in the second range only"],
    [45, 115, "Overlap: first mask only, clip in the second range only"],
    [130, 45, "Overlap: second mask only, no clip"],
    [80, 45, "Overlap: both masks, no clip"],
    [265, 45, "Chain: in all three masks, no clip"],
    [265, 90, "Chain: in all three masks, on the clip in the third range"],
    [320, 45, "Chain: third mask only, no clip"],
    [110, 280, "Missed mask holding another missed mask: on a clip only in the second one's range"]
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

var panels = [ov, chain, missed];
for (var i = 0; i < panels.length; i++) {
    mark(panels[i].grey, "the clip below");
}
mark(ov.inner, "the second mask");
mark(ov.five, "the clip in both ranges");
mark(ov.seven, "the clip in the second range");
mark(chain.third, "the third mask");
mark(chain.content, "the clip");
mark(missed.clip, "the clip");
