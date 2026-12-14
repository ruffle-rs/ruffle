// AVM1 prints 15 significant digits, so a number that isn't a small integer is
// printed as m * 2^e, with m split into 26-bit halves when it's 1e15 or more.
function exact(n) {
    if (isNaN(n) || !isFinite(n)) {
        return String(n);
    }
    if (n == 0) {
        return 1 / n < 0 ? "-0" : "0";
    }
    var sign = n < 0 ? "-" : "";
    var m = Math.abs(n);
    var e = 0;
    while (m != Math.floor(m)) {
        m *= 2;
        e--;
    }
    while (m >= 9007199254740992) {
        m /= 2;
        e++;
    }
    var mantissa = m < 1e15 ? String(m) : "(" + Math.floor(m / 67108864) + " * 2^26 + " + (m % 67108864) + ")";
    return e == 0 ? sign + mantissa : sign + mantissa + " * 2^" + e;
}

// The entries are printed in 1/65536.
function terms(clip) {
    var m = clip.transform.matrix;
    return "a " + exact(m.a * 65536) + " b " + exact(m.b * 65536) + " c " + exact(m.c * 65536) + " d " + exact(m.d * 65536);
}

function readback(clip) {
    return "_rotation reads " + exact(clip._rotation) + ", _xscale " + exact(clip._xscale) + ", _yscale " + exact(clip._yscale);
}

function reset(clip) {
    clip._xscale = 100;
    clip._yscale = 100;
    clip._rotation = 0;
}

_root.attachMovie("holder", "h", 1);
var h = _root.h;

var angles = [-0.1, -33.4, -180, -270, 360.1, 393.4, 1980521 / 65536, 32768, 1000000.3, 1 / 0];
var i = 0;
while (i < angles.length) {
    reset(h);
    h._rotation = angles[i];
    trace("_rotation set to " + angles[i] + ": " + terms(h) + "; " + readback(h));
    i = i + 1;
}

var scales = [{x: 63, y: 150}, {x: -5, y: 100}, {x: -63, y: -150}, {x: 0, y: 100}, {x: 0.001, y: 100},
    {x: 1000000, y: 100}, {x: 10000000, y: 100}];
i = 0;
while (i < scales.length) {
    var scale = scales[i];
    reset(h);
    h._rotation = 33.4;
    h._xscale = scale.x;
    h._yscale = scale.y;
    trace("_rotation 33.4, then _xscale " + scale.x + " and _yscale " + scale.y + ": " + terms(h) + "; " + readback(h));
    reset(h);
    h._xscale = scale.x;
    h._yscale = scale.y;
    h._rotation = 33.4;
    trace("_xscale " + scale.x + " and _yscale " + scale.y + ", then _rotation 33.4: " + terms(h) + "; " + readback(h));
    i = i + 1;
}

// Some of the cases above again, each on a newly attached clip instead of a reset one.
var fresh = _root.attachMovie("holder", "fresh1", 2);
fresh._rotation = -33.4;
trace("new clip, _rotation set to -33.4: " + terms(fresh) + "; " + readback(fresh));
fresh = _root.attachMovie("holder", "fresh2", 3);
fresh._rotation = 1 / 0;
trace("new clip, _rotation set to Infinity: " + terms(fresh) + "; " + readback(fresh));
fresh = _root.attachMovie("holder", "fresh3", 4);
fresh._rotation = 33.4;
fresh._xscale = 0;
trace("new clip, _rotation 33.4, then _xscale 0: " + terms(fresh) + "; " + readback(fresh));
fresh = _root.attachMovie("holder", "fresh4", 5);
fresh._xscale = -63;
fresh._yscale = -150;
fresh._rotation = 33.4;
trace("new clip, _xscale -63 and _yscale -150, then _rotation 33.4: " + terms(fresh) + "; " + readback(fresh));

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
trace("// Done");
