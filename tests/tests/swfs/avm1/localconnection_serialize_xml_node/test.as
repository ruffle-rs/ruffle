// Test how Flash serializes XMLNode instances over LocalConnection.

var directNode = new XMLNode(1, "direct");
directNode.marker = "direct marker";

var nestedNode = new XMLNode(1, "nested");
nestedNode.marker = "nested marker";

var payload = new Object();
payload.node = nestedNode;
payload.marker = "retained";

var receiver = new LocalConnection();

receiver.onReceiveData = function(receivedDirect, receivedPayload) {
    trace("Direct XMLNode type: " + typeof(receivedDirect));
    trace("Direct XMLNode is undefined: " +
        (receivedDirect === undefined));

    trace("Nested payload marker: " + receivedPayload.marker);
    trace("Nested XMLNode type: " + typeof(receivedPayload.node));
    trace("Nested XMLNode is undefined: " +
        (receivedPayload.node === undefined));
};

trace("Connected: " + receiver.connect("xml_node_serialization"));

var sender = new LocalConnection();

sender.send(
    "xml_node_serialization",
    "onReceiveData",
    directNode,
    payload
);
