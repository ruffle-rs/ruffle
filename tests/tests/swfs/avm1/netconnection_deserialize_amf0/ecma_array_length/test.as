trace("--- AMF0 ECMAArray oversized length deserialization ---");

var connection = new NetConnection();

var responder = new Object();

responder.onResult = function(value) {
    trace("0x80000000 length: " + value.aboveI32.length);
    trace("0xFFFFFFFF length: " + value.maxU32.length);

    // Verify that the associative properties were still deserialized.
    trace("0x80000000 marker: " + value.aboveI32.marker);
    trace("0xFFFFFFFF marker: " + value.maxU32.marker);
};

responder.onStatus = function(info) {
    trace("Responder status: " + info.code);
};

connection.onStatus = function(info) {
    trace("Connection status: " + info.code);
};

connection.connect("http://localhost:8000/test1");
connection.call("test.ecmaArrayLength", responder);
