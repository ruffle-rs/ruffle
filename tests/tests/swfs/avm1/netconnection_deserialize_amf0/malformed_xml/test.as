trace("--- Starting malformed AMF0 XML test ---");

var connection = new NetConnection();

var responder = new Object();

var OriginalObject = Object;
var ignoreWhiteGetterCalls = 0;

var getterInstalled = OriginalObject.prototype.addProperty.call(
    XML.prototype,
    "ignoreWhite",
    function() {
        ignoreWhiteGetterCalls++;
        trace("ignoreWhite getter called: " + ignoreWhiteGetterCalls);
        throw "Intentional ignoreWhite getter exception";
    },
    null
);

trace("ignoreWhite getter installed: " + getterInstalled);

// The ordinary XML constructor should not invoke the inherited getter.
try {
    new XML("<direct-constructor/>");
    trace("Direct XML constructor returned");
} catch (e) {
    trace("Direct XML constructor threw: " + e);
}

trace("Getter calls after direct constructor: " + ignoreWhiteGetterCalls);

responder.onResult = function(received) {
    trace("--- Malformed AMF0 XML response ---");
    trace("XML type: " + typeof(received));
    trace("ignoreWhite getter calls: " + ignoreWhiteGetterCalls);

    if (received != undefined && received != null) {
        trace("XML status: " + received.status);
        trace("XML string: " + received.toString());
    } else {
        trace("XML value: " + received);
    }
};

connection.connect("http://localhost:8000/test1");
connection.call("test.malformedXml", responder);
