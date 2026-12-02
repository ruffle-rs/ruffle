var OriginalArray = Array;

// Replace the global constructor before the AMF response is decoded.
_global.Array = null;

function inspectArray(label, value) {
    trace(label + ".type=" + typeof(value));
    trace(label + ".isNull=" + (value === null));
    trace(label + ".isUndefined=" + (value === undefined));

    if (value === undefined || value === null) {
        return;
    }

    // Use the saved native constructor, not the replaced global.
    trace(label + ".isArray=" + (value instanceof OriginalArray));
    trace(label + ".length=" + value.length);
    trace(label + "[0]=" + value[0]);
    trace(label + "[1]=" + value[1]);
    trace(label + ".extra=" + value.extra);
}

var connection = new NetConnection();
var responder = new Object();

responder.onResult = function(received) {
    trace("Global Array is null: " + (_global.Array === null));

    inspectArray("StrictArray", received.strictArray);
    inspectArray("ECMAArray", received.ecmaArray);
};

responder.onStatus = function(info) {
    trace("NetConnection status: " + info.code);
};

connection.connect("http://localhost:8000/test1");
connection.call("probe.arrayConstructorFallback", responder);
