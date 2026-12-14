var so = SharedObject.getLocal("AMF0XmlNodeUnsupported", "/");

if (so.data.saved === undefined) {
    trace("--- Initialize SharedObject ---");

    var node = new XMLNode(1, "root");
    node.marker = "xml node marker";

    so.data.node = node;
    so.data.saved = true;

    trace("Flush result: " + so.flush());
} else {
    trace("--- Reload SharedObject ---");

    var value = so.data.node;

    trace("Has own node property: " +
        so.data.hasOwnProperty("node"));

    trace("Loaded type: " + typeof(value));
    trace("Loaded undefined: " + (value === undefined));
    trace("Loaded null: " + (value === null));

    if (value !== undefined && value !== null) {
        trace("Loaded marker: " + value.marker);
        trace("Loaded node name: " + value.nodeName);
    }
}
