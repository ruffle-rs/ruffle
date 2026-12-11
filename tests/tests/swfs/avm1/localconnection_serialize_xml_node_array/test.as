var receiver = new LocalConnection();

receiver.onReceiveArrays = function(xmlNodeArray, undefinedArray) {
    trace("--- XMLNode Array ---");
    trace("Length: " + xmlNodeArray.length);
    trace("Index 0 is own property: " +
        xmlNodeArray.hasOwnProperty("0"));
    trace("Index 0 is undefined: " +
        (xmlNodeArray[0] === undefined));
    trace("Index 1 is own property: " +
        xmlNodeArray.hasOwnProperty("1"));
    trace("Index 1 value: " + xmlNodeArray[1]);

    trace("--- Explicit Undefined Array ---");
    trace("Length: " + undefinedArray.length);
    trace("Index 0 is own property: " +
        undefinedArray.hasOwnProperty("0"));
    trace("Index 0 is undefined: " +
        (undefinedArray[0] === undefined));
    trace("Index 1 is own property: " +
        undefinedArray.hasOwnProperty("1"));
    trace("Index 1 value: " + undefinedArray[1]);
};

trace("Connected: " + receiver.connect("xml_node_array"));

var xmlNode = new XMLNode(1, "node");
xmlNode.marker = "XMLNode marker";

var xmlNodeArray = new Array();
xmlNodeArray[0] = xmlNode;
xmlNodeArray[1] = "after";

var undefinedArray = new Array();
undefinedArray[0] = undefined;
undefinedArray[1] = "after";

var sender = new LocalConnection();

sender.send(
    "xml_node_array",
    "onReceiveArrays",
    xmlNodeArray,
    undefinedArray
);
