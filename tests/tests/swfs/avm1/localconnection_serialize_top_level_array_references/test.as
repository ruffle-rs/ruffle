// Test repeated references, references inside nested objects, and self-reference.

var receiver = new LocalConnection();

receiver.onRepeatedReferences = function(received) {
    trace("--- Repeated references in top-level array ---");
    trace("Elements share identity: " + (received[0] === received[1]));
    trace("First value: " + received[0].value);
    trace("Second value: " + received[1].value);
};

receiver.onNestedReferences = function(received) {
    trace("--- Repeated references in nested object ---");
    trace("Properties share identity: " +
        (received[0].p === received[0].q));
    trace("Property value: " + received[0].p.value);
};

receiver.onSelfReference = function(received) {
    trace("--- Self-reference in top-level array ---");
    trace("Array refers to itself: " + (received[0] === received));
};

trace("Connected: " + receiver.connect("top_level_array_references"));

var sender = new LocalConnection();

// 1. [s, s]: the same object occupies two array elements.
var shared = new Object();
shared.value = "repeated";

var repeatedArray = new Array();
repeatedArray[0] = shared;
repeatedArray[1] = shared;

sender.send(
    "top_level_array_references",
    "onRepeatedReferences",
    repeatedArray
);

// 2. [{p: s, q: s}]: the same object is referenced by two properties
// of an object nested inside the top-level array.
var nestedShared = new Object();
nestedShared.value = "nested";

var nestedObject = new Object();
nestedObject.p = nestedShared;
nestedObject.q = nestedShared;

var nestedArray = new Array();
nestedArray[0] = nestedObject;

sender.send(
    "top_level_array_references",
    "onNestedReferences",
    nestedArray
);

// 3. a[0] = a: the top-level array references itself.
var selfArray = new Array();
selfArray[0] = selfArray;

sender.send(
    "top_level_array_references",
    "onSelfReference",
    selfArray
);
