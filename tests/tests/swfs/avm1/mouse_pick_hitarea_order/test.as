// Logs which hitArea getters run when the mouse moves, and in which order.
var clicks = [
    [100, 100, "Clips on top of each other, on all of them"],
    [20, 20, "Clips on top of each other, on the bottom clip only"],
    [260, 75, "Mask, inside it on every clip"],
    [300, 75, "Mask, outside it on every clip"],
    [450, 85, "Two masks, inside both on every clip"],
    [380, 20, "Two masks, outside both on the bottom clip only"],
    [100, 270, "Second mask closing the first one's range, inside both"],
    [20, 220, "Second mask closing the first one's range, outside both on the bottom clip only"],
    [260, 280, "Mask inside another mask's range, inside both on every clip"],
    [300, 280, "Mask inside another mask's range, outside the outer mask on the inner mask"]
];
var panels = [nested, nested, masked, masked, two, two, closing, closing, inside, inside];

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

var click = -1;
var order = [];
var hit = "nothing";

// Starts a new list of getters when the mouse goes into another square.
function updateClick() {
    var now = clickUnderMouse();
    if (now != click) {
        click = now;
        order = [];
    }
}

function watch(panel, mc, what) {
    mc.addProperty("hitArea", function() {
        _root.updateClick();
        // Only the first call counts, since players may pick more than once.
        if (_root.panels[_root.click] == panel && (", " + _root.order.join(", ") + ", ").indexOf(", " + what + ", ") == -1) {
            _root.order.push(what);
        }
        return undefined;
    }, null);
    mc.onPress = function() {
        _root.hit = what;
    };
}

watch(nested, nested.bottom, "bottom clip");
watch(nested, nested.parent.lower, "lower child of the middle clip");
watch(nested, nested.parent.upper, "upper child of the middle clip");
watch(nested, nested.top, "top clip");
watch(masked, masked.bottom, "bottom clip");
watch(masked, masked.mask, "mask");
watch(masked, masked.masked, "masked clip");
watch(masked, masked.above, "clip above");
watch(two, two.bottom, "bottom clip");
watch(two, two.lower, "lower mask");
watch(two, two.between, "clip between the masks");
watch(two, two.upper, "upper mask");
watch(two, two.above, "clip above");
watch(closing, closing.bottom, "bottom clip");
watch(closing, closing.lower, "first mask");
watch(closing, closing.masked, "masked clip");
watch(closing, closing.upper, "second mask");
watch(inside, inside.bottom, "bottom clip");
watch(inside, inside.outer, "outer mask");
watch(inside, inside.inner, "inner mask");
watch(inside, inside.masked, "masked clip");
watch(inside, inside.above, "clip above");

var listener = {};
listener.onMouseUp = function() {
    updateClick();
    trace(label(click));
    trace("  getters run: " + order.join(", "));
    trace("  pressed: " + hit);
    hit = "nothing";
};
Mouse.addListener(listener);
