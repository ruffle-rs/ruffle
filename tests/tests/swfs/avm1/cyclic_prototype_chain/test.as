// An object whose prototype chain contains a cycle: its __proto__ is itself.
var a = {x: 42};
a.__proto__ = a;

// Resolving a variable through a `with` scope tests property membership
// (has_property) on the scope object, which walks the prototype chain.
// The cyclic chain must terminate with the property reported as absent,
// not recurse until the native stack overflows.
with (a) {
	trace("x: " + x);
	trace("missing: " + missing);
}

// Enumerating the object (get_keys) walks the same chain. It must
// terminate, yielding only the object's own enumerable keys.
var count = 0;
for (var k in a) {
	trace("key: " + k);
	count++;
}
trace("count: " + count);

// Sanity check: ordinary prototype inheritance still resolves.
function Base() {}
Base.prototype.inherited = "from Base.prototype";
var b = new Base();
trace("b.inherited: " + b.inherited);

fscommand("quit");
