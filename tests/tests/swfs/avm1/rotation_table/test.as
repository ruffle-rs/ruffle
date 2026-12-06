// How _rotation, _xscale and _yscale build a clip's matrix. Each matrix term is printed in
// 1/65536, read through localToGlobal: local (3276.8, 0) px is 65536 twips, which maps to (a, b)
// twips, and local (0, 3276.8) to (c, d).

function terms(clip) {
    var p = {x: 3276.8, y: 0};
    clip.localToGlobal(p);
    var q = {x: 0, y: 3276.8};
    clip.localToGlobal(q);
    var o = {x: 0, y: 0};
    clip.localToGlobal(o);
    var a = Math.round((p.x - o.x) * 20);
    var b = Math.round((p.y - o.y) * 20);
    var c = Math.round((q.x - o.x) * 20);
    var d = Math.round((q.y - o.y) * 20);
    return "a " + a + " b " + b + " c " + c + " d " + d;
}

function readback(clip) {
    return "_rotation reads " + clip._rotation + ", _xscale " + clip._xscale + ", _yscale " + clip._yscale;
}

function reset(clip) {
    clip._xscale = 100;
    clip._yscale = 100;
    clip._rotation = 0;
}

_root.attachMovie("holder", "h", 1);
var h = _root.h;

// 0 to 89.95 degrees in steps of 0.05, then 33.25 to 33.5 in steps of 0.01
var k = 0;
while (k < 91) {
    var line = "";
    var j = 0;
    var n = k < 90 ? 20 : 25;
    while (j < n) {
        var deg = k < 90 ? (k * 20 + j) / 20 : (3325 + j) / 100;
        h._rotation = deg;
        var p = {x: 3276.8, y: 0};
        h.localToGlobal(p);
        if (j != 0) line = line + ", ";
        line = line + deg + ": " + Math.round(p.x * 20) + " " + Math.round(p.y * 20);
        j = j + 1;
    }
    trace("rotation, then cos and sin in 1/65536: " + line);
    k = k + 1;
}

var odd = [-0.1, -33.4, -180, 360.1, 393.4, 720.25, 1000000.3, 1e15, 1e-10, 0 / 0, 1 / 0,
    "33.4", "abc", undefined, true];
var names = ["-0.1", "-33.4", "-180", "360.1", "393.4", "720.25", "1000000.3", "1e15",
    "1e-10", "NaN", "Infinity", "the string 33.4", "the string abc", "undefined", "true"];
var i = 0;
while (i < odd.length) {
    reset(h);
    h._rotation = 10;
    h._rotation = odd[i];
    trace("_rotation set to " + names[i] + " (after 10): " + terms(h) + "; " + readback(h));
    i = i + 1;
}

var scales = [[63, 150], [-5, 100], [-63, -150], [0, 100], [0.001, 100], [1000000, 100],
    [10000000, 100]];
i = 0;
while (i < scales.length) {
    reset(h);
    h._rotation = 33.4;
    h._xscale = scales[i][0];
    h._yscale = scales[i][1];
    trace("_rotation 33.4, then _xscale " + scales[i][0] + " and _yscale " + scales[i][1] + ": " + terms(h) + "; " + readback(h));
    reset(h);
    h._xscale = scales[i][0];
    h._yscale = scales[i][1];
    h._rotation = 33.4;
    trace("_xscale " + scales[i][0] + " and _yscale " + scales[i][1] + ", then _rotation 33.4: " + terms(h) + "; " + readback(h));
    i = i + 1;
}


trace("square placed rotated (a 54775, b 35981, c -35981, d 54775): " + terms(_root.placed_x));
_root.placed_x._xscale = 100;
trace("then _xscale set to 100: " + terms(_root.placed_x));
_root.placed_r._rotation = _root.placed_r._rotation;
trace("another, _rotation set to what it reads: " + terms(_root.placed_r));
trace("square placed skewed (a 65536, b 0, c 32768, d 65536): " + terms(_root.skew_r) + "; " + readback(_root.skew_r));
_root.skew_r._rotation = 30;
trace("then _rotation set to 30: " + terms(_root.skew_r) + "; " + readback(_root.skew_r));
_root.skew_x._xscale = 50;
trace("another, _xscale set to 50: " + terms(_root.skew_x) + "; " + readback(_root.skew_x));
_root.skew_y._yscale = 50;
trace("another, _yscale set to 50: " + terms(_root.skew_y) + "; " + readback(_root.skew_y));
