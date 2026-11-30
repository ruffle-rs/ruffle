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
function runTest(callback) {
    if (curY == 25) throw new Error();
    var mc = draw(curX, curY, 5, 5, callback);
    trace(mc.hitTest(curX + 2, curY + 2, true));
    curX += 5;
    if (curX == 25) {
        curX = 0;
        curY += 5;
    }
    return mc;
}
function runTestWithAlphas(callback) {
    runTest(function(mc) { callback(mc, 100); });
    runTest(function(mc) { callback(mc, 50); });
    runTest(function(mc) { callback(mc, 0); });
}

// BG
draw(0, 0, 25, 25, function(mc) {
    mc.beginFill(0x00FFFF, 100);
});

trace("// beginFill(undefined)");
runTestWithAlphas(function(mc, alpha) {
    mc.beginFill(undefined, alpha);
});
trace("// beginFill(null)");
runTestWithAlphas(function(mc, alpha) {
    mc.beginFill(null, alpha);
});
trace("// beginFill(undefined) overwriting previous fill color")
runTestWithAlphas(function(mc, alpha) {
    mc.beginFill(0xFFFF00, 100);
    mc.beginFill(undefined, alpha);
});
trace("// beginFill(0xFFFFFFFF)");
runTestWithAlphas(function(mc, alpha) {
    mc.beginFill(0xFFFFFFFF, alpha);
});
trace("// beginFill(NaN)");
runTestWithAlphas(function(mc, alpha) {
    mc.beginFill(NaN, alpha);
});
trace("// beginFill(\"foo\")");
runTestWithAlphas(function(mc, alpha) {
    mc.beginFill("foo", alpha);
});
trace("// beginFill(new TestColor(0xFFFF00))");
runTestWithAlphas(function(mc, alpha) {
    mc.beginFill(new TestColor(0xFFFF00), alpha);
});
trace("// beginFill(new TestStringColor(\"16776960\"))");
runTestWithAlphas(function(mc, alpha) {
    mc.beginFill(new TestStringColor("16776960"), alpha);
});
trace("// beginFill(0xFFFF00, undefined)");
runTest(function(mc) {
    mc.beginFill(0xFFFF00, undefined);
});