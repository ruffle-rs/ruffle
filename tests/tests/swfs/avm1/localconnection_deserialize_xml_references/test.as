// Test LocalConnection reference handling for repeated references to
// the same E4X XML document within a single top-level argument.

var sharedXml = new XML("<root marker=\"shared\"/>");

var objectPayload = new Object();
objectPayload.first = sharedXml;
objectPayload.second = sharedXml;

var arrayPayload = new Array();
arrayPayload[0] = sharedXml;
arrayPayload[1] = sharedXml;

var receiver = new LocalConnection();

receiver.onReceiveData = function(receivedObject, receivedArray) {
    trace("--- XML references in object properties ---");
    trace("First type: " + typeof(receivedObject.first));
    trace("Second type: " + typeof(receivedObject.second));
    trace("First value: " + receivedObject.first);
    trace("Second value: " + receivedObject.second);
    trace("Same identity: " +
        (receivedObject.first === receivedObject.second));

    trace("--- XML references in array elements ---");
    trace("First type: " + typeof(receivedArray[0]));
    trace("Second type: " + typeof(receivedArray[1]));
    trace("First value: " + receivedArray[0]);
    trace("Second value: " + receivedArray[1]);
    trace("Same identity: " +
        (receivedArray[0] === receivedArray[1]));
    trace("First is containing object: " +
        (receivedObject.first === receivedObject));

    trace("Second is containing object: " +
        (receivedObject.second === receivedObject));
};

trace("Connected: " +
    receiver.connect("xml_reference_deserialization"));

var sender = new LocalConnection();

sender.send(
    "xml_reference_deserialization",
    "onReceiveData",
    objectPayload,
    arrayPayload
);
