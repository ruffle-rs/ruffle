// Tests global functions operating on strings which are compiled to separate
// actions: length, mblength, substring, mbsubstring, ord, mbord, chr and mbchr.
//
// All results are escaped, as they may contain characters which can't be
// traced.
function show(value) {
    return typeof value + " " + escape(value);
}

var noisy = {
    toString: function() { trace("toString called"); return "abc"; },
    valueOf: function() { trace("valueOf called"); return 2; }
};
var types = [undefined, null, true, 5, 1.5, 0 / 0, "", {}, [1, 2], noisy];
var typeNames = ["undefined", "null", "true", "5", "1.5", "NaN", "empty string", "{}", "[1, 2]", "noisy"];
var texts = ["a", "abc"];
var codeUnits = [
    [0xE9, 0x62], [0x105, 0x62], [0x3042, 0x3044, 0x3046], [0xD83D, 0xDE00, 0x62], [0xD83D, 0x62], [0xDE00, 0x62], [0xFFFE, 0x62],
    [0x65, 0x301], [0x82, 0xA0, 0x62], [0xC4, 0x85, 0x62]
];
for (var i = 0; i < codeUnits.length; i++) {
    var text = "";
    for (var j = 0; j < codeUnits[i].length; j++) {
        text += String.fromCharCode(codeUnits[i][j]);
    }
    texts.push(text);
}

trace("// length, ord");
for (var i = 0; i < types.length; i++) {
    trace(typeNames[i]);
    trace("length: " + show(length(types[i])));
    trace("mblength: " + show(mblength(types[i])));
    trace("ord: " + show(ord(types[i])));
    trace("mbord: " + show(mbord(types[i])));
}
for (var i = 0; i < texts.length; i++) {
    var text = texts[i];
    trace(escape(text) + ": length " + show(length(text)) + ", mblength " + show(mblength(text)) + ", ord " + show(ord(text)) + ", mbord " + show(mbord(text)));
}

trace("// chr");
function character(name, code) {
    var single = chr(code);
    var multi = mbchr(code);
    trace(name + ": chr " + show(single) + " (length " + length(single) + "), mbchr " + show(multi) + " (length " + length(multi) + ")");
}
var codes = [
    1, 9, 65, 127, 128, 150, 233, 255, 256, 261, 321, 12354, 33440, 55295, 55296, 56832, 57344, 65279, 65533, 65534, 65535, 65536,
    65601, 128512, 4294967361, 65.9, 0, -1, -65, -65471, 0 / 0, 1 / 0
];
for (var i = 0; i < codes.length; i++) {
    character(codes[i], codes[i]);
}
var strings = ["65", "0x41", "a", ""];
for (var i = 0; i < strings.length; i++) {
    character("\"" + strings[i] + "\"", strings[i]);
}
for (var i = 0; i < types.length; i++) {
    character(typeNames[i], types[i]);
}

trace("// substring");
var ranges = [
    [1, 2], [2, 2], [0, 2], [-1, 2], [-5, 2], [1, 0], [2, -1], [2, -2], [1, 5], [1, 6], [1, 100], [5, 1], [5, 2], [6, 1], [100, 1],
    [1.9, 2.9], [0 / 0, 0 / 0], [1 / 0, 1], [1, 1 / 0], [2147483647, 2147483647],
    [2, 2147483647], [4294967298, 4294967298], [-2147483648, 1], [2, -2147483648]
];
for (var i = 0; i < ranges.length; i++) {
    var start = ranges[i][0];
    var count = ranges[i][1];
    trace(start + ", " + count + ": " + substring("abcde", start, count) + ", " + mbsubstring("abcde", start, count));
}
trace("\"2\", \"2\": " + substring("abcde", "2", "2") + ", " + mbsubstring("abcde", "2", "2"));
trace("undefined, 2: " + substring("abcde", undefined, 2) + ", " + mbsubstring("abcde", undefined, 2));
trace("2, undefined: " + substring("abcde", 2, undefined) + ", " + mbsubstring("abcde", 2, undefined));
trace("null, null: " + substring("abcde", null, null) + ", " + mbsubstring("abcde", null, null));
trace("null, 2: " + substring("abcde", null, 2) + ", " + mbsubstring("abcde", null, 2));
trace("true, 2: " + substring("abcde", true, 2) + ", " + mbsubstring("abcde", true, 2));
for (var i = 0; i < texts.length; i++) {
    trace(escape(texts[i]) + ": " + show(substring(texts[i], 2, 1)) + ", " + show(mbsubstring(texts[i], 2, 1)));
}
for (var i = 0; i < types.length; i++) {
    trace(typeNames[i] + ": " + show(substring(types[i], 1, 2)) + ", " + show(mbsubstring(types[i], 1, 2)));
}

trace("// order of coercions");
function argument(name, value) {
    return {
        name: name,
        value: value,
        toString: function() { trace(this.name + " toString"); return String(this.value); },
        valueOf: function() { trace(this.name + " valueOf"); return this.value; }
    };
}
trace("substring: " + substring(argument("string", "abcde"), argument("start", 2), argument("count", 3)));
trace("mbsubstring: " + mbsubstring(argument("string", "abcde"), argument("start", 2), argument("count", 3)));
