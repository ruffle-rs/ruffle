function draw(x, y, w, h, callback)
{
    var x2 = x + w;
    var y2 = y + h;
    var depth = _root.getNextHighestDepth();
    var mc = _root.createEmptyMovieClip("mc_" + depth, depth);
    callback(mc);
    mc.moveTo(x, y);
    mc.lineTo(x, y2);
    mc.lineTo(x2, y2);
    mc.lineTo(x2, y);
    mc.lineTo(x, y);
    mc.endFill();
    return mc;
}

var curX = 0;
var curY = 0;
function test(callback) {
    if (curY == 15) throw new Error();
    var mc = draw(curX, curY, 5, 5, callback);
    trace(mc.hitTest(curX + 2, curY + 2, true));
    curX += 5;
    if (curX == 15) {
        curX = 0;
        curY += 5;
    }
    return mc;
}

// BG
draw(0, 0, 15, 15, function(mc) {
    mc.beginFill(0x00FFFF, 100);
});

// Test undefined color (should draw nothing)
test(function(mc) {
    mc.beginFill(undefined, 100);
});
// Test null color (should draw black)
test(function(mc) {
    mc.beginFill(null, 100);
});
// Test undefined alpha (should draw invisible, equivalent to alpha = 0)
test(function(mc) {
    mc.beginFill(0xFFFF00, undefined);
});
// Test overwriting a previous fill color with `undefined`
test(function(mc) {
    mc.beginFill(0xFFFF00, 100);
    mc.beginFill(undefined, 100);
});
// Test 0xFFFFFFFF, should draw white: unlike with AVM2's Graphics,
// there's no weird special case for it here
test(function(mc) {
    mc.beginFill(0xFFFFFFFF, 100);
});
// Test NaN, should draw black
test(function(mc) {
    mc.beginFill(NaN, 100);
});
// Test a non-numeric string, should draw black like NaN
test(function(mc) {
    mc.beginFill("foo", 100);
});
// Test a class with valueOf() and toString()
// Should get coerced to number via valueOf()
test(function(mc) {
    mc.beginFill(new TestColor(0xFFFF00), 100);
});
// Test a class with only toString()
// Should draw black, and toString() should not be called
test(function(mc) {
    mc.beginFill(new TestStringColor("16776960"), 100);
});
