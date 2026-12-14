trace("--- Starting SharedObject XML error persistence test ---");

var so = SharedObject.getLocal("AMF0XmlStringificationErrorPersists", "/");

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

// Include ordinary data that may survive the failed flush.
so.data.savedBeforeError = "persisted";
so.data.payload = xml;

trace("--- Flush SharedObject ---");

try {
    so.flush();
    trace("Flush returned normally");
} catch (e) {
    trace("Flush threw: " + e);
}

trace("Attribute toString calls: " + attributeToStringCalls);

// Deliberately do NOT clean up or flush again.
