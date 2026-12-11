var attributeToStringCalls = 0;

function makeThrowingAttribute(errorMessage) {
    var value = new Object();

    value.toString = function() {
        attributeToStringCalls++;
        throw errorMessage;
    };

    return value;
}

// Two throwing attributes on one document exercise the case where
// an earlier attribute conversion error has already been retained.
var firstXml = new XML("<first/>");
var firstAttributes = firstXml.firstChild.attributes;
var firstAttribute = makeThrowingAttribute(
    "First XML attribute conversion error"
);
var secondAttribute = makeThrowingAttribute(
    "First XML attribute conversion error"
);

firstAttributes["a"] = firstAttribute;
firstAttributes["b"] = secondAttribute;

// A second XML document in the same array exercises retaining an
// existing deferred error while classifying another XML document.
var secondXml = new XML("<second/>");
var secondAttributes = secondXml.firstChild.attributes;
secondAttributes["c"] = makeThrowingAttribute(
    "Second XML attribute conversion error"
);

// A separate send argument exercises retaining the first error across
// multiple arguments to LocalConnection.send().
var thirdXml = new XML("<third/>");
var thirdAttributes = thirdXml.firstChild.attributes;
thirdAttributes["d"] = makeThrowingAttribute(
    "Third XML attribute conversion error"
);

trace("Attribute objects retained: " +
    (firstAttributes["a"] === firstAttribute &&
     firstAttributes["b"] === secondAttribute));

var values = new Array();
values[0] = firstXml;
values[1] = secondXml;

var receiver = new LocalConnection();
receiver.onReceive = function(receivedValues, receivedXml) {
    trace("--- Receiver callback after send error ---");
    trace("Argument type: " + typeof receivedValues);
    trace("Is Array: " + (receivedValues instanceof Array));

    if (receivedValues instanceof Array) {
        trace("Length: " + receivedValues.length);
        trace("First XML: " + receivedValues[0]);
        trace("Second XML: " + receivedValues[1]);
    }

    trace("Second argument: " + receivedXml);
};

receiver.connect("xml_stringification_error");

var sender = new LocalConnection();

trace("--- Send LocalConnection ---");

try {
    sender.send(
        "xml_stringification_error",
        "onReceive",
        values,
        thirdXml
    );
    trace("Send returned normally");
} catch (e) {
    trace("Send threw: " + e);
}

trace("Attribute toString calls: " + attributeToStringCalls);
