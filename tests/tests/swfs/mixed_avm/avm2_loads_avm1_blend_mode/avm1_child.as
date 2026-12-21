// Loaded by Test.as (AVM2), which sets blendMode of this movie on INIT. This
// movie reads blendMode of its root and sets it to 15 in its first frame,
// then exchanges blendMode values with the loader in two phases:
//  1. This movie sets blendMode to each of `values`, and the loader reads it.
//  2. The loader sets blendMode to each of its values, and this movie reads it.
//
// The two movies can't call each other, so they take turns using the position
// of this movie's root, which both of them see: this movie writes _x and the
// loader writes y. Each side waits until the other one has copied its counter,
// so every value is read exactly once, whatever order the movies run in.
//
// Phase 1: this movie sets a value and writes its step number to _x, the
// loader reads blendMode and copies the step number to y. After the last
// value, this movie writes -1 to _x.
// Phase 2: the loader sets a value and writes 100 + its step number to y, this
// movie reads blendMode and copies it to _x. At the end, the loader writes -1
// to y.
//
// Before each value, blendMode is set to "invert", so that a value which
// doesn't change it can be told apart from one that does.

var self = this;
var values = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 255,
    15.5, 258, 271, -241, "darken", "shader", "foo", "", undefined, null
];

function show(mode) {
    return typeof mode + " \"" + mode + "\"";
}

trace("avm1: initial: " + show(this.blendMode));
this.blendMode = 15;
trace("avm1: after blendMode = 15: " + show(this.blendMode));

var step = 0;
this.onEnterFrame = function() {
    var y = self._y;
    if (step < values.length) {
        if (y == step) {
            var value = values[step];
            self.blendMode = "invert";
            self.blendMode = value;
            trace("avm1: blendMode = " + show(value) + ": " + show(self.blendMode));
            step++;
            self._x = step;
        }
    } else if (step == values.length) {
        if (y == step) {
            self._x = -1;
            step++;
        }
    } else if (y == -1) {
        trace("avm1: done");
        delete self.onEnterFrame;
    } else if (y >= 100 && y != self._x) {
        trace("avm1: blendMode: " + show(self.blendMode));
        self._x = y;
    }
};
