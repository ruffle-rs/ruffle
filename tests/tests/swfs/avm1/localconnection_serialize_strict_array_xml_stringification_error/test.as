var attributeToStringCalls = 0;
var inheritedToStringCalls = 0;

function makeThrowingAttribute(errorMessage) {
    var value = new Object();

    value.toString = function() {
        attributeToStringCalls++;
        throw errorMessage;
    };

    return value;
}

function InheritedToString() {}

InheritedToString.prototype.toString = function() {
    inheritedToStringCalls++;
    return "Inherited toString should not run";
};

// These attributes have their own throwing toString functions.
// They must not be invoked after the first conversion error.
var firstXml = new XML("<first/>");
var firstAttributes = firstXml.firstChild.attributes;
var firstAttribute = makeThrowingAttribute(
    "First XML attribute conversion error"
);
var secondAttribute = makeThrowingAttribute(
    "Second XML attribute conversion error"
);

firstAttributes["a"] = firstAttribute;
firstAttributes["b"] = secondAttribute;

var secondXml = new XML("<second/>");
var secondAttributes = secondXml.firstChild.attributes;
var thirdAttribute = makeThrowingAttribute(
    "Second XML document attribute conversion error"
);

secondAttributes["c"] = thirdAttribute;

// Control case: an ordinary object with no own toString function.
var plainXml = new XML("<plain/>");
plainXml.firstChild.attributes["ordinary"] = new Object();

// Exercise Flash's fallback conversions after a previous XML
// attribute conversion has already thrown.
var fallbackXml = new XML("<fallback/>");
var fallbackAttributes = fallbackXml.firstChild.attributes;

fallbackAttributes["string"] = "hello";
fallbackAttributes["number"] = 5;
fallbackAttributes["boolean"] = true;
fallbackAttributes["nullValue"] = null;
fallbackAttributes["undefinedValue"] = undefined;

var inheritedObject = new InheritedToString();
fallbackAttributes["inheritedToString"] = inheritedObject;

var nonFunctionToStringObject = new Object();
nonFunctionToStringObject.toString = "notfn";
fallbackAttributes["nonFunctionToString"] = nonFunctionToStringObject;

var functionValue = function() {};
fallbackAttributes["function"] = functionValue;

var arrayValue = new Array();
arrayValue[0] = 1;
arrayValue[1] = 2;
fallbackAttributes["array"] = arrayValue;

var dateValue = new Date(0);
fallbackAttributes["date"] = dateValue;

fallbackAttributes["object"] = new Object();

// LocalConnection serializes arguments last-to-first.
// This argument is processed first and establishes the deferred error.
var triggerXml = new XML("<trigger/>");
var triggerAttributes = triggerXml.firstChild.attributes;
var triggerAttribute = makeThrowingAttribute(
    "Trigger XML attribute conversion error"
);

triggerAttributes["d"] = triggerAttribute;

trace("Attribute objects retained: " +
    (firstAttributes["a"] === firstAttribute &&
     firstAttributes["b"] === secondAttribute &&
     secondAttributes["c"] === thirdAttribute &&
     triggerAttributes["d"] === triggerAttribute &&
     fallbackAttributes["inheritedToString"] === inheritedObject &&
     fallbackAttributes["nonFunctionToString"] === nonFunctionToStringObject &&
     fallbackAttributes["function"] === functionValue &&
     fallbackAttributes["array"] === arrayValue &&
     fallbackAttributes["date"] === dateValue));

var values = new Array();
values[0] = firstXml;
values[1] = secondXml;
values[2] = plainXml;
values[3] = fallbackXml;

var receiver = new LocalConnection();

receiver.onReceive = function(receivedValues, receivedTriggerXml) {
    trace("--- Receiver callback after send error ---");
    trace("Argument type: " + typeof receivedValues);
    trace("Is Array: " + (receivedValues instanceof Array));

    if (receivedValues instanceof Array) {
        trace("Length: " + receivedValues.length);
        trace("First XML: " + receivedValues[0]);
        trace("Second XML: " + receivedValues[1]);
        trace("Third XML: " + receivedValues[2]);

        var receivedFallbackAttributes =
            receivedValues[3].firstChild.attributes;

        trace("Fallback string: " +
            receivedFallbackAttributes["string"]);
        trace("Fallback number: " +
            receivedFallbackAttributes["number"]);
        trace("Fallback boolean: " +
            receivedFallbackAttributes["boolean"]);
        trace("Fallback null: " +
            receivedFallbackAttributes["nullValue"]);
        trace("Fallback undefined: " +
            receivedFallbackAttributes["undefinedValue"]);
        trace("Fallback inherited toString: " +
            receivedFallbackAttributes["inheritedToString"]);
        trace("Fallback non-function toString: " +
            receivedFallbackAttributes["nonFunctionToString"]);
        trace("Fallback function: " +
            receivedFallbackAttributes["function"]);
        trace("Fallback array: " +
            receivedFallbackAttributes["array"]);

        var actualDateString =
            receivedFallbackAttributes["date"].toString();
        var expectedDateString = dateValue.toString();

        trace("Fallback date: " + actualDateString);
        trace("Expected Date.toString: " + expectedDateString);
        trace("Fallback date matches Date.toString: " +
            (actualDateString == expectedDateString));

        trace("Fallback plain object: " +
            receivedFallbackAttributes["object"]);
    }

    trace("Trigger XML: " + receivedTriggerXml);
};

receiver.connect("xml_stringification_error");

var sender = new LocalConnection();

trace("--- Send LocalConnection ---");

try {
    sender.send(
        "xml_stringification_error",
        "onReceive",
        values,
        triggerXml
    );
    trace("Send returned normally");
} catch (e) {
    trace("Send threw: " + e);
}

trace("Attribute toString calls: " + attributeToStringCalls);
trace("Inherited toString calls: " + inheritedToStringCalls);
