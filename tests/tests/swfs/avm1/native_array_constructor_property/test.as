// Replaces the global Array with various values, and checks what the arrays
// created by the player (i.e. not by calling a constructor from a script) get
// as their prototype and constructor.

var originalArray = Array;
var originalFilter = flash.filters.ConvolutionFilter;
var originalFormat = TextFormat;
var hasOwn = Object.prototype.hasOwnProperty;
var custom = {name: "custom"};
var source = [3, 1, 2];
var filter = new originalFilter(1, 1, [7]);
var format = new originalFormat();
format.tabStops = [10, 20];

function describe(value) {
    if (value === undefined) {
        return "undefined";
    }
    if (value === originalArray) {
        return "original Array";
    }
    if (value === originalArray.prototype) {
        return "original Array.prototype";
    }
    if (value === Object.prototype) {
        return "Object.prototype";
    }
    if (value === custom) {
        return "custom";
    }
    if (value === replacement) {
        return "replacement";
    }
    return typeof value + " " + value;
}

function traceArray(name, array) {
    trace("  " + name + ": length " + array.length
        + ", own __proto__ " + hasOwn.call(array, "__proto__") + " " + describe(array.__proto__)
        + ", own constructor " + hasOwn.call(array, "constructor") + " " + describe(array.constructor));
}

function getArguments() {
    return arguments;
}

// Arrays created in other ways than by a literal.
function traceAllArrays() {
    traceArray("arguments", getArguments(1, 2, 3));
    traceArray("split", "a,b".split(","));
    traceArray("split without delimiter", "a,b".split());
    traceArray("concat", originalArray.prototype.concat.call(source, 4));
    traceArray("slice", originalArray.prototype.slice.call(source, 1));
    traceArray("splice", originalArray.prototype.splice.call([1, 2, 3, 4], 1, 2));
    traceArray("sort", originalArray.prototype.sort.call(source, 8));
    traceArray("Array()", originalArray(1, 2));
    traceArray("new Array()", new originalArray(1, 2));
    traceArray("ConvolutionFilter.matrix", filter.matrix);
    traceArray("TextFormat.tabStops", format.tabStops);
    traceArray("MovieClip.filters", _root.filters);
}

var replacement = originalArray;

function replace(name, value, all) {
    trace("// " + name);
    replacement = value;
    _global.Array = value;
    traceArray("literal", [1]);
    if (all) {
        traceAllArrays();
    }
    _global.Array = originalArray;
}

replace("original", originalArray, true);
replace("function", function() {}, true);
replace("object without prototype", {}, true);
replace("object with prototype", {prototype: custom}, true);

replace("prototype is undefined", {prototype: undefined}, false);
replace("prototype is null", {prototype: null}, false);
replace("prototype is a number", {prototype: 5}, false);
replace("prototype is a string", {prototype: "abc"}, false);
replace("prototype is a boolean", {prototype: false}, false);

var inheriting = {};
inheriting.__proto__ = {prototype: custom};
replace("inherited prototype", inheriting, false);

var withGetter = {};
withGetter.addProperty("prototype", function() { return custom; }, null);
replace("prototype getter", withGetter, false);

var withUndefinedGetter = {};
withUndefinedGetter.addProperty("prototype", function() { return undefined; }, null);
replace("prototype getter returning undefined", withUndefinedGetter, false);

var withResolve = {};
withResolve.__resolve = function(name) {
    trace("  __resolve " + name);
    return custom;
};
replace("prototype from __resolve", withResolve, false);

var deleted = {prototype: custom};
delete deleted.prototype;
replace("deleted prototype", deleted, false);

var deletedFromFunction = function() {};
ASSetPropFlags(deletedFromFunction, "prototype", 0, 7);
trace("delete: " + delete deletedFromFunction.prototype);
replace("function with deleted prototype", deletedFromFunction, false);

var withoutProto = {};
withoutProto.__proto__ = undefined;
replace("object without __proto__ and prototype", withoutProto, false);

replace("movie clip without prototype", _root.createEmptyMovieClip("clip", 1), false);
_root.clip.prototype = custom;
replace("movie clip with prototype", _root.clip, false);

replace("number", 5, false);
replace("string", "abc", false);
replace("boolean", true, false);
replace("null", null, false);
replace("undefined", undefined, false);

trace("// deleted");
replacement = undefined;
delete _global.Array;
traceArray("literal", [1]);
traceAllArrays();
