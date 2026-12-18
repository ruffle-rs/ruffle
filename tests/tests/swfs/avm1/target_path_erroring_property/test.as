// Target path resolution must not crash when a property access
// on the path fails; the path simply does not resolve, and the
// tellTarget block runs with the target unchanged.

function throwingGetter() {
	throw "getter threw";
}

// A virtual property whose getter throws, on a target path.
var holder = {};
holder.addProperty("child", throwingGetter, null);

trace("// tellTarget(\"holder.child\")");
tellTarget("holder.child") {
	trace("inside tellTarget");
}
trace("survived throwing getter");
trace("");

// A prototype chain deeper than the recursion limit, with the
// target property missing: the lookup fails instead of resolving.
var deep = {};
var current = deep;
for (var i = 0; i < 300; i++) {
	var next = {};
	current.__proto__ = next;
	current = next;
}

trace("// tellTarget(\"deep.missing\")");
tellTarget("deep.missing") {
	trace("inside tellTarget");
}
trace("survived deep prototype chain");
trace("");

// Positive control: an ordinary clip path still resolves.
this.createEmptyMovieClip("mc", 1);
trace("// tellTarget(\"mc\")");
tellTarget("mc") {
	trace(_name);
}

fscommand("quit");
