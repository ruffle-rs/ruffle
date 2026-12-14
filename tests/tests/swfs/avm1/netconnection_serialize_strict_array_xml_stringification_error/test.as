trace("--- NetConnection StrictArray XML Stringification Error ---");

var connection = new NetConnection();
connection.connect("http://localhost:8000/");

var responder = new Object();
responder.onResult = function(result) {
    trace("Unexpected result");
};

var attributeToStringCalls = 0;
var attributeValue = new Object();

attributeValue.toString = function() {
    attributeToStringCalls++;
    throw "Intentional XML attribute conversion error";
};

var xml = new XML("<root/>");
xml.firstChild.attributes["test"] = attributeValue;

var values = new Array();
values[0] = xml;

trace("Attribute object retained: " +
    (xml.firstChild.attributes["test"] === attributeValue));
	
trace("--- NetConnection addHeader ---");

try {
    connection.addHeader("test", true, xml);
    trace("addHeader returned normally");
} catch (e) {
    trace("addHeader threw: " + e);
}

trace("--- NetConnection call ---");

try {
    connection.call("test.strictArrayXml", responder, values);
    trace("Call returned normally");
} catch (e) {
    trace("Call threw: " + e);
}

trace("Attribute toString calls: " + attributeToStringCalls);
