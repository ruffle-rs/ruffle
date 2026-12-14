trace("--- NetConnection XMLNode Serialization ---");

var connection = new NetConnection();
connection.connect("http://localhost:8000/");

var responder = new Object();
responder.onResult = function(result) {
    trace("Unexpected result");
};

// XMLNode used as an addHeader value.
var headerNode = new XMLNode(1, "header");
headerNode.marker = "header marker";

// XMLNode passed as a top-level call argument.
var directNode = new XMLNode(1, "direct");
directNode.marker = "direct marker";

// XMLNode nested inside an ordinary object.
var nestedNode = new XMLNode(1, "nested");
nestedNode.marker = "nested marker";

var payload = new Object();
payload.marker = "retained";
payload.node = nestedNode;

// XMLNode nested inside a StrictArray.
var arrayNode = new XMLNode(1, "array");
arrayNode.marker = "array marker";

var values = new Array();
values[0] = arrayNode;
values[1] = "array sibling";

trace("--- NetConnection addHeader ---");
connection.addHeader("xmlNode", true, headerNode);

trace("--- NetConnection call ---");
connection.call(
    "test.xmlNodeSerialization",
    responder,
    directNode,
    payload,
    values
);
