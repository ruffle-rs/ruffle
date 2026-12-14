var sharedXml = new XML("<root marker=\"shared\"/>");

var receiver = new LocalConnection();

receiver.onArrayCase = function(payload) {
    trace("XML reference resolves to containing array: " +
        (payload.items[0] === payload.items));
};

receiver.onObjectCase = function(payload) {
    trace("XML reference resolves to nested object: " +
        (payload.n.x === payload.n));
};

trace("Connected: " +
    receiver.connect("xml_reference_receive_cache"));

// Case 1: The XML reference inside the array resolves to the array.
//
// Wire references:
//   0: arrayPayload
//   1: sharedXml
//   2: items

var items = new Array();
items[0] = sharedXml;

var arrayPayload = new Object();
arrayPayload.y = sharedXml;
arrayPayload.items = items;

// Case 2: The XML reference inside n resolves to n.
//
// Wire references:
//   0: objectPayload
//   1: sharedXml
//   2: n

var n = new Object();
n.x = sharedXml;

var objectPayload = new Object();
objectPayload.z = sharedXml;
objectPayload.n = n;

var sender = new LocalConnection();

sender.send(
    "xml_reference_receive_cache",
    "onArrayCase",
    arrayPayload
);

sender.send(
    "xml_reference_receive_cache",
    "onObjectCase",
    objectPayload
);
