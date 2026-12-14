trace("--- Starting AMF0 XML array stringification error test ---");

var so = SharedObject.getLocal("AMF0XmlArrayStringificationError", "/");
so.clear();

var attributeToStringCalls = 0;
var attributeValue = new Object();

attributeValue.toString = function() {
    attributeToStringCalls++;
    throw "Intentional XML attribute conversion error";
};

var xml = new XML("<root/>");
var attributes = xml.firstChild.attributes;
attributes["test"] = attributeValue;

trace("Attribute object retained: " +
    (attributes["test"] === attributeValue));

var payload = new Array();
payload[0] = xml;

so.data.payload = payload;

trace("--- Flush SharedObject ---");

try {
    so.flush();
    trace("Flush returned normally");
} catch (e) {
    trace("Flush threw: " + e);
}

trace("Attribute toString calls: " + attributeToStringCalls);

// Remove the problematic value and leave a deterministic SharedObject.
delete so.data.payload;
so.data.savedAfterFailure = true;
trace("Cleanup flush returned: " + so.flush());
