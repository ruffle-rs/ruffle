var so = SharedObject.getLocal("AMF0XmlAttributeThrow", "/");

var attributeToStringCalled = false;
var attributeValue = new Object();

attributeValue.toString = function() {
    attributeToStringCalled = true;
    throw "Intentional XML attribute conversion error";
};

var node = new XMLNode(1, "root");
var attributes = node.attributes;
attributes["test"] = attributeValue;

trace("Attribute object retained: " +
    (attributes["test"] === attributeValue));

so.data.payload = node;

trace("--- Flush SharedObject ---");

try {
    so.flush();
    trace("Flush returned normally");
} catch (e) {
    trace("Flush threw: " + e);
}

trace("Attribute toString called: " + attributeToStringCalled);

// Remove the problematic value before player teardown.
delete so.data.payload;

// Persist an ordinary value so the test produces a SharedObject fixture.
so.data.savedAfterFailure = true;
trace("Cleanup flush returned: " + so.flush());
