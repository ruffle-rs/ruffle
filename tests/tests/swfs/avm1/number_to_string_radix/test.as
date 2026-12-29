// Tests Number.toString with different values and radixes. The results are
// escaped, as they may contain characters which can't be traced.
var values = [
    0, 1, -1, 10, 35, 36, 255, -255, 1.5, -1.5, 0.5, 1e10, 65535, 2147483647, 2147483648, -2147483647, -2147483648, -2147483649,
    4294967295, 4294967296, 4294967301, -4294967301, 1e21, -1e21, 1e300, 0 / 0, 1 / 0, -1 / 0
];
var radixes = [2, 3, 8, 10, 16, 36];

function describe(name, value) {
    var results = [];
    for (var i = 0; i < radixes.length; i++) {
        results.push(escape(value.toString(radixes[i])));
    }
    trace(name + ": " + results.join(", "));
}

trace("// values");
for (var i = 0; i < values.length; i++) {
    describe(values[i], values[i]);
}

trace("// radixes");
var others = [
    1, 0, -1, -16, 37, 100, 2.9, 1.9, 36.9, 65538, 4294967298, 0 / 0, 1 / 0, "16", " 16", "0x10", "1e1", "", "x", undefined, null, true, false, {}, [16]
];
for (var i = 0; i < others.length; i++) {
    var name = typeof others[i] == "string" ? "\"" + others[i] + "\"" : typeof others[i] + " " + others[i];
    trace(name + ": " + escape((255).toString(others[i])) + ", " + escape((1.5).toString(others[i])));
}
trace("no arguments: " + (255).toString() + ", " + (1.5).toString());
trace("two arguments: " + (255).toString(16, 2));
trace("noisy: " + (255).toString({
    valueOf: function() { trace("radix valueOf called"); return 16; },
    toString: function() { trace("radix toString called"); return "2"; }
}));

trace("// objects");
trace("new Number(255): " + new Number(255).toString(16));
trace("new Number(\"0xFF\"): " + new Number("0xFF").toString(2));
trace("Number.prototype: " + Number.prototype.toString(16));
trace("called on 255: " + Number.prototype.toString.call(255, 16));
trace("called on \"255\": " + Number.prototype.toString.call("255", 16));
trace("called on {}: " + Number.prototype.toString.call({}, 16));
trace("called on undefined: " + Number.prototype.toString.call(undefined, 16));
var number = new Number(255);
number.valueOf = function() {
    trace("valueOf called");
    return 1;
};
trace("overridden valueOf: " + number.toString(16));
