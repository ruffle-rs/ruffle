trace("// mc = _root.attachMovie(\"Clip\", \"clip\", 0)");
var mc = _root.attachMovie("Clip", "clip", 0);
trace("// clip");
trace(clip);
trace("");

trace("// clip == mc");
trace(clip == mc);
trace("");

trace("// mc._x");
trace(mc._x);
trace("");

trace("// mc._y");
trace(mc._y);
trace("");

trace("// mc = _root.attachMovie(\"BOGUS\", \"clip\", 0)");
var mc = _root.attachMovie("BOGUS", "clip", 0);
trace("// mc");
trace(mc);
trace("");

trace("// clip == mc");
trace(clip == mc);
trace("");


trace("// mc = _root.attachMovie(\"Clip\", \"clip\", 0, {_x: 100, _y: 50, foo: \"foo\"})");
var mc = _root.attachMovie("Clip", "clip", 0, {_x: 100, _y: 50, foo: "foo"});
trace("// clip == mc");
trace(clip == mc);
trace("");

trace("// mc._x");
trace(mc._x);
trace("");

trace("// mc._y");
trace(mc._y);
trace("");

trace("// mc.foo");
trace(mc.foo);
trace("");


trace("// mc = _root.attachMovie(\"Clip\", \"clip\", -1)");
var mc = _root.attachMovie("Clip", "clip", -1);
trace("// clip == mc");
trace(clip == mc);
trace("");

trace("// mc._x");
trace(mc._x);
trace("");

trace("// mc._y");
trace(mc._y);
trace("");


trace("// mc2 = _root.attachMovie(\"Clip\", \"clip2\", 2130690044)");
var mc2 = _root.attachMovie("Clip", "clip2", 2130690044);
trace("// mc2");
trace(mc2);
trace("");


trace("// mc3 = _root.attachMovie(\"Clip\", \"clip2\", 2130690045)");
var mc3 = _root.attachMovie("Clip", "clip2", 2130690045);
trace("// mc3");
trace(mc3);
trace("");

// Case-insensitive in all SWF versions
trace("// mc4 = _root.attachMovie(\"cLiP\", \"clip2\", 33)");
var mc4 = _root.attachMovie("cLiP", "clip4", 33);
trace("// mc4");
trace(mc4);
trace("");
