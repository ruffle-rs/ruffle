// Compares clip references with `===`, `==` and `switch`. The references
// are taken before and after renaming a clip (also with a new clip at the
// old path), passed through function arguments and return values, compared
// with `this` inside a method of the clip, and taken to clips that were
// removed (with and without a new clip at the same path), and to two clips
// with the same name.

function same(x, y) {
    return x === y;
}

function ident(x) {
    return x;
}

function t(label, value) {
    trace(label + ": " + value);
}

createEmptyMovieClip("a", getNextHighestDepth());
var r = a;
a._name = "b";
var s = b;

trace("// Renamed clip");
t("r == b", r == b);
t("r === b", r === b);
t("r !== b", r !== b);
t("same(r, b)", same(r, b));
t("ident(r) === b", ident(r) === b);
t("r === r", r === r);
t("same(r, r)", same(r, r));
t("s === b", s === b);
t("r === s", r === s);
t("same(r, s)", same(r, s));
t("r === _level0.b", r === _level0.b);
t("r === \"_level0.b\"", r === "_level0.b");

switch (r) {
    case s:
        trace("switch (r): case s");
        break;
    default:
        trace("switch (r): default");
}

trace("// Different clips");
createEmptyMovieClip("c", getNextHighestDepth());
t("r === c", r === c);
t("r == c", r == c);
t("same(r, c)", same(r, c));

trace("// this");
b.getThis = function() {
    return this;
};
b.isThis = function(x) {
    return this === x;
};
t("b.getThis() === r", b.getThis() === r);
t("r === b.getThis()", r === b.getThis());
t("b.isThis(r)", b.isThis(r));
t("b.isThis(s)", b.isThis(s));
t("b.isThis(c)", b.isThis(c));
t("this === _root", this === _root);
t("this === _level0", this === _level0);

trace("// Removed clip");
createEmptyMovieClip("d", getNextHighestDepth());
var d1 = d;
var d2 = d;
d.removeMovieClip();
t("typeof d1", typeof d1);
t("d1 == undefined", d1 == undefined);
t("d1 === undefined", d1 === undefined);
t("d1 == null", d1 == null);
t("d1 === null", d1 === null);
t("d1 == d1", d1 == d1);
t("d1 === d1", d1 === d1);
t("same(d1, d1)", same(d1, d1));
t("d1 == d2", d1 == d2);
t("d1 === d2", d1 === d2);
t("same(d1, d2)", same(d1, d2));
t("d1 == b", d1 == b);
t("d1 === b", d1 === b);
t("same(d1, b)", same(d1, b));
t("d1 === {}", d1 === {});

trace("// Two removed clips");
createEmptyMovieClip("e", getNextHighestDepth());
var e1 = e;
e.removeMovieClip();
t("d1 == e1", d1 == e1);
t("d1 === e1", d1 === e1);
t("same(d1, e1)", same(d1, e1));

trace("// Removed and recreated clip");
createEmptyMovieClip("f", getNextHighestDepth());
var f1 = f;
f.removeMovieClip();
createEmptyMovieClip("f", getNextHighestDepth());
var f2 = f;
t("f1 == f2", f1 == f2);
t("f1 === f2", f1 === f2);
t("same(f1, f2)", same(f1, f2));
t("f1 === f", f1 === f);

trace("// Renamed clip and a new clip at its old path");
createEmptyMovieClip("h", getNextHighestDepth());
var h1 = h;
h._name = "h_moved";
createEmptyMovieClip("h", getNextHighestDepth());
var h2 = h;
t("h1 == h2", h1 == h2);
t("h1 === h2", h1 === h2);
t("same(h1, h2)", same(h1, h2));
t("h1 === h_moved", h1 === h_moved);
t("h2 === h", h2 === h);

trace("// Two clips with the same name");
var g1 = createEmptyMovieClip("g", getNextHighestDepth());
var g2 = createEmptyMovieClip("g", getNextHighestDepth());
g1._x = 1;
g2._x = 2;
t("g1._x", g1._x);
t("g2._x", g2._x);
t("g1 == g2", g1 == g2);
t("g1 === g2", g1 === g2);
t("same(g1, g2)", same(g1, g2));

trace("Done");
