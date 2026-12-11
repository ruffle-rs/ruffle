// Exercise primitive values passed as individual NetConnection.call arguments.
// The request body is captured by the test harness through log_fetch.
trace("--- Testing NetConnection Top-Level Primitive Serialization ---");

var connection = new NetConnection();
connection.connect("http://localhost:8000/");

var responder = new Object();
responder.onResult = function(result) {
    trace("Received result");
};

connection.call(
    "test.primitives",
    responder,
    undefined,
    null,
    true,
    42.5,
    "value"
);
