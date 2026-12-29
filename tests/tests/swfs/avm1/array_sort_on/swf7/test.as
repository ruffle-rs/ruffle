// Tests Array.sortOn with different types of fields and options.
//
// Every case sorts the same elements. Their fields differ in what they contain:
// strings differing in case, numbers, values of different types, and fields
// with and without duplicates. The resulting order is traced using the "id"
// of the elements.
function create() {
    return [
        {id: "a", name: "beta", size: 10, mixed: "10", word: "d", rank: 30},
        {id: "b", name: "Alpha", size: 9, mixed: 9, word: "B", rank: 4},
        {id: "c", name: "alpha", size: 100, mixed: true, word: "a", rank: 100},
        {id: "d", name: "Gamma", size: -1, mixed: undefined, word: "D", rank: -2},
        {id: "e", name: "gamma", size: 10.5, mixed: null, word: "c", rank: 5},
        {id: "f", name: "beta", size: 9, mixed: "9", word: "e", rank: 20}
    ];
}

function quote(value) {
    if (value === undefined) {
        return "undefined";
    } else if (typeof value == "string") {
        return "\"" + value + "\"";
    } else if (value instanceof Array) {
        var elements = [];
        for (var i = 0; i < value.length; i++) {
            elements.push(quote(value[i]));
        }
        return "[" + elements.join(", ") + "]";
    }
    return String(value);
}

function order(items) {
    if (!(items instanceof Array)) {
        return typeof items + " " + items;
    }
    var result = [];
    for (var i = 0; i < items.length; i++) {
        result.push(items[i] instanceof Object ? items[i].id : quote(items[i]));
    }
    return result.join(" ");
}

function run(field, options) {
    var items = create();
    var result = arguments.length > 1 ? items.sortOn(field, options) : items.sortOn(field);
    var name = quote(field) + (arguments.length > 1 ? ", " + quote(options) : "");
    trace(name + ": " + (result === items ? "same" : order(result)) + ", " + order(items));
}

trace("// single field");
var arrayLike = {length: 1};
arrayLike[0] = "name";
arrayLike.toString = function() { return "array-like"; };
var fields = ["name", "size", "mixed", "word", "rank", "missing", "id", "", undefined, null, 5, true, {}, arrayLike];
for (var i = 0; i < fields.length; i++) {
    run(fields[i]);
}
var items = create();
var result = items.sortOn();
trace("no arguments: " + typeof result + ", " + order(items));

trace("// options");
var options = [
    0, 1, 2, 4, 8, 16, 3, 5, 9, 17, 18, 10, 12, 20, 24, 28, 31, 32, 64, -1, 1.9, 4294967298, 0 / 0, "1", "2", "x", undefined, null, true, [2], {}
];
for (var i = 0; i < options.length; i++) {
    run("name", options[i]);
    run("size", options[i]);
    run("mixed", options[i]);
    run("word", options[i]);
    run("rank", options[i]);
}

trace("// multiple fields");
run(["name", "size"]);
run(["size", "name"]);
run(["size", "name"], 16);
run(["size", "name"], 2);
run(["size", "name"], [16, 0]);
run(["size", "name"], [0, 2]);
run(["size", "name"], [18, 2]);
run(["size", "name"], [16]);
run(["size", "name"], [16, 0, 0]);
run(["size", "name"], [8, 0]);
run(["size", "name"], [0, 8]);
run(["size", "name"], [4, 4]);
run(["size", "name"], [4, 0]);
run(["size", "name"], [0, 4]);
run(["size", "word"], [0, 4]);
run(["size", "name"], ["16", "2"]);
run(["name"]);
run(["name"], [2]);
run([]);
run([], 2);
run(["missing", "name"]);
run([undefined, "name"]);

trace("// other elements");
function sort(name, items, field, options) {
    var result = options == undefined ? items.sortOn(field) : items.sortOn(field, options);
    trace(name + ": " + order(result) + ", " + order(items));
}
sort("primitives", [3, 1, 20, 2], "id");
sort("primitives, numeric", [3, 1, 20, 2], "id", 16);
sort("primitives, descending", [3, 1, 20, 2], "id", 2);
sort("strings by length", ["ccc", "a", "bb"], "length");
sort("mixed", [{id: "z"}, 5, {id: "a"}, "k", undefined], "id");
sort("empty", [], "id");
sort("empty, unique", [], "id", 4);
sort("empty, indices", [], "id", 8);
sort("one element, unique", [{id: "a"}], "id", 4);
var sparse = [{id: "c"}];
sparse[3] = {id: "a"};
sort("sparse", sparse, "id");

trace("// getters and inherited properties");
function Item(id, value) {
    this.id = id;
    this.value = value;
    this.addProperty("virtual", function() {
        trace("getter called");
        return this.value;
    }, null);
}
Item.prototype.inherited = "k";
trace("virtual property: " + new Item("a", 3).virtual);
sort("virtual", [new Item("a", 3), new Item("b", 1), new Item("c", 2)], "virtual");
var above = new Item("b", 1);
above.inherited = "m";
var below = new Item("c", 2);
below.inherited = "b";
sort("inherited", [new Item("a", 3), above, below], "inherited");
sort("noisy", [
    {id: "a", key: {toString: function() { trace("toString called"); return "2"; }}},
    {id: "b", key: {toString: function() { trace("toString called"); return "1"; }}}
], "key");
sort("noisy, numeric", [
    {id: "a", key: {valueOf: function() { trace("valueOf called"); return 2; }}},
    {id: "b", key: {valueOf: function() { trace("valueOf called"); return 1; }}}
], "key", 16);

trace("// constants");
trace(Array.CASEINSENSITIVE + " " + Array.DESCENDING + " " + Array.UNIQUESORT + " " + Array.RETURNINDEXEDARRAY + " " + Array.NUMERIC);
