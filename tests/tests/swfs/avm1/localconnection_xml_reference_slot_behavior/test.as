var sharedXml = new XML("<root marker=\"shared\"/>");

var objectPayload = new Object();
objectPayload.first = sharedXml;
objectPayload.second = sharedXml;

var arrayPayload = new Array();
arrayPayload[0] = sharedXml;
arrayPayload[1] = sharedXml;

var receiver = new LocalConnection();

receiver.onSingleObject = function(payload) {
    trace("--- Repeated XML in One Object Argument ---");

    trace("First type: " + typeof(payload.first));
    trace("Second type: " + typeof(payload.second));

    trace("First is XML: " + (payload.first instanceof XML));
    trace("Second is XML: " + (payload.second instanceof XML));

    trace("First is undefined: " + (payload.first === undefined));
    trace("Second is undefined: " + (payload.second === undefined));

    trace("Same identity: " + (payload.first === payload.second));
};

receiver.onSingleArray = function(payload) {
    trace("--- Repeated XML in One Array Argument ---");

    trace("First type: " + typeof(payload[0]));
    trace("Second type: " + typeof(payload[1]));

    trace("First is XML: " + (payload[0] instanceof XML));
    trace("Second is XML: " + (payload[1] instanceof XML));

    trace("First is undefined: " + (payload[0] === undefined));
    trace("Second is undefined: " + (payload[1] === undefined));

    trace("Same identity: " + (payload[0] === payload[1]));
};

receiver.onObjectThenXml = function(payload, laterXml) {
    trace("--- Object Followed by XML Argument ---");

    trace("First is containing object: " +
        (payload.first === payload));

    trace("Second is containing object: " +
        (payload.second === payload));

    trace("Later argument is XML: " + (laterXml instanceof XML));
    trace("Later argument value: " + laterXml);
};

receiver.onArrayThenXml = function(payload, laterXml) {
    trace("--- Array Followed by XML Argument ---");

    trace("First is containing array: " + (payload[0] === payload));
    trace("Second is containing array: " + (payload[1] === payload));

    trace("Later argument is XML: " + (laterXml instanceof XML));
    trace("Later argument value: " + laterXml);
};

receiver.onXmlThenObject = function(earlierXml, payload) {
    trace("--- XML Argument Followed by Object ---");

    trace("Earlier argument is XML: " + (earlierXml instanceof XML));
    trace("Earlier argument value: " + earlierXml);

    trace("First object property is XML: " +
        (payload.first instanceof XML));

    trace("Second object property is XML: " +
        (payload.second instanceof XML));
};

receiver.onRepeatedXmlArguments = function(firstXml, secondXml) {
    trace("--- Repeated Top-Level XML Arguments ---");

    trace("First argument is XML: " + (firstXml instanceof XML));
    trace("Second argument is XML: " + (secondXml instanceof XML));

    trace("First value: " + firstXml);
    trace("Second value: " + secondXml);

    trace("Same identity: " + (firstXml === secondXml));
};

// The same XML document appears in properties of the object argument and
// elements of the array argument.
receiver.onObjectAndArray = function(objectArgument, arrayArgument) {
    trace("--- Shared XML Across Object and Array Arguments ---");

    trace("First object property is containing object: " +
        (objectArgument.first === objectArgument));
    trace("Second object property is containing object: " +
        (objectArgument.second === objectArgument));

    trace("First array element is XML: " +
        (arrayArgument[0] instanceof XML));
    trace("Second array element is undefined: " +
        (arrayArgument[1] === undefined));
};

trace("Connected: " +
    receiver.connect("xml_reference_slot_behavior"));

var sender = new LocalConnection();

sender.send(
    "xml_reference_slot_behavior",
    "onSingleObject",
    objectPayload
);

sender.send(
    "xml_reference_slot_behavior",
    "onSingleArray",
    arrayPayload
);

sender.send(
    "xml_reference_slot_behavior",
    "onObjectThenXml",
    objectPayload,
    sharedXml
);

sender.send(
    "xml_reference_slot_behavior",
    "onArrayThenXml",
    arrayPayload,
    sharedXml
);

sender.send(
    "xml_reference_slot_behavior",
    "onXmlThenObject",
    sharedXml,
    objectPayload
);

sender.send(
    "xml_reference_slot_behavior",
    "onRepeatedXmlArguments",
    sharedXml,
    sharedXml
);

sender.send(
    "xml_reference_slot_behavior",
    "onObjectAndArray",
    objectPayload,
    arrayPayload
);
