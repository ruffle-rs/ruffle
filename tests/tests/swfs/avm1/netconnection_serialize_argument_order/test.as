trace("--- NetConnection.call Argument Serialization Order ---");

var connection = new NetConnection();
connection.connect("http://localhost:8000/");

var responder = new Object();
responder.onResult = function(result) {
};

responder.onStatus = function(info) {
};

function makeXml(label, throwOnToString) {
    var attributeValue = new Object();

    attributeValue.toString = function() {
        trace("attribute.toString: " + label);

        if (throwOnToString) {
            throw label + " XML attribute conversion error";
        }

        return label;
    };

    var xml = new XML("<root/>");
    xml.firstChild.attributes["value"] = attributeValue;

    return xml;
}

// ------------------------------------------------------------
// Successful serialization: all three conversions must happen
// in first-to-last order.
// ------------------------------------------------------------

trace("--- Successful call ---");

var first = makeXml("first", false);
var second = makeXml("second", false);
var third = makeXml("third", false);

connection.call(
    "test.successfulOrder",
    responder,
    first,
    second,
    third
);

trace("Successful call returned");

// ------------------------------------------------------------
// Error handling: the first argument's error must be retained.
// Subsequent attribute conversions must not overwrite it.
// ------------------------------------------------------------

trace("--- Throwing call ---");

var firstError = makeXml("first-error", true);
var secondError = makeXml("second-error", true);
var thirdError = makeXml("third-error", true);

try {
    connection.call(
        "test.throwingOrder",
        responder,
        firstError,
        secondError,
        thirdError
    );

    trace("Throwing call returned normally");
} catch (e) {
    trace("Throwing call threw: " + e);
}
