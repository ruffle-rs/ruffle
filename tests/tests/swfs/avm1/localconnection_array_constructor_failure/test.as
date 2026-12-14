// LocalConnection reconstructs AMF0 ECMAArray and StrictArray arguments
// without consulting the script-visible global Array constructor. Make that
// binding unavailable to verify that both values are still reconstructed.
//
// The ECMAArray has dense entries before an explicit undefined entry forces
// ECMAArray encoding, covering deserialization of its dense portion.
var savedArrayConstructor = _global.Array;

var receiver = new LocalConnection();
receiver.onReceiveArrays = function(ecmaValue, strictValue) {
    trace("ECMAArray result type: " + typeof(ecmaValue));
    trace("ECMAArray length: " + ecmaValue.length);
    trace("ECMAArray dense object type: " + typeof(ecmaValue[0]));
    trace("ECMAArray dense object marker: " +
        (typeof(ecmaValue[0]) == "object" ? ecmaValue[0].marker : "missing"));
    trace("ECMAArray dense number: " + ecmaValue[1]);
    trace("ECMAArray explicit undefined: " +
        (typeof(ecmaValue[2]) == "undefined"));

    trace("StrictArray result type: " + typeof(strictValue));

    // Restore the global as soon as the arguments have been deserialized.
    _global.Array = savedArrayConstructor;
    trace("Restored Array constructor: " + (typeof(_global.Array) == "function"));
};
trace("Connected: " + receiver.connect("array_constructor_failure"));

var sender = new LocalConnection();

// The first two entries exercise dense ECMAArray deserialization. The
// explicit undefined entry forces LocalConnection to use ECMAArray encoding.
var ecmaArray = new Array();
ecmaArray[0] = {marker: "dense-object"};
ecmaArray[1] = 42;
ecmaArray[2] = undefined;

// A dense array with no undefined/function/display-object values is encoded
// as a StrictArray.
var strictArray = ["strict-first", "strict-second"];

trace("Original Array constructor: " + (typeof(savedArrayConstructor) == "function"));
_global.Array = undefined;
sender.send(
    "array_constructor_failure",
    "onReceiveArrays",
    ecmaArray,
    strictArray
);
