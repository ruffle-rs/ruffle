trace("--- XML.toString ---");

var xmlFailCalls = 0;
var xmlLaterCalls = 0;

var xml = new XML("<root><first/><second/></root>");

var xmlFail = new Object();
xmlFail.toString = function() {
    xmlFailCalls++;
    throw "Intentional XML.toString attribute error";
};

var xmlLater = new Object();
xmlLater.toString = function() {
    xmlLaterCalls++;
    return "later";
};

xml.firstChild.firstChild.attributes["fail"] = xmlFail;
xml.firstChild.lastChild.attributes["later"] = xmlLater;

trace("First attribute retained: " +
    (xml.firstChild.firstChild.attributes["fail"] === xmlFail));

trace("Later attribute retained: " +
    (xml.firstChild.lastChild.attributes["later"] === xmlLater));

try {
    xml.toString();
    trace("XML.toString returned normally");
} catch (e) {
    trace("XML.toString threw: " + e);
}

trace("XML failing toString calls: " + xmlFailCalls);
trace("XML later toString calls: " + xmlLaterCalls);


trace("--- SharedObject.flush ---");

var so = SharedObject.getLocal("AMF0XmlErrorTraversal", "/");
so.clear();

var soFailCalls = 0;
var soLaterCalls = 0;

var soXml = new XML("<root><first/><second/></root>");

var soFail = new Object();
soFail.toString = function() {
    soFailCalls++;
    throw "Intentional SharedObject XML attribute error";
};

var soLater = new Object();
soLater.toString = function() {
    soLaterCalls++;
    return "later";
};

soXml.firstChild.firstChild.attributes["fail"] = soFail;
soXml.firstChild.lastChild.attributes["later"] = soLater;

trace("First attribute retained: " +
    (soXml.firstChild.firstChild.attributes["fail"] === soFail));

trace("Later attribute retained: " +
    (soXml.firstChild.lastChild.attributes["later"] === soLater));

so.data.payload = soXml;

try {
    so.flush();
    trace("Flush returned normally");
} catch (e) {
    trace("Flush threw: " + e);
}

trace("SharedObject failing toString calls: " + soFailCalls);
trace("SharedObject later toString calls: " + soLaterCalls);

// Verify that the failed flush did not prevent a subsequent valid flush.
delete so.data.payload;
so.data.savedAfterFailure = true;
trace("Cleanup flush returned: " + so.flush());
