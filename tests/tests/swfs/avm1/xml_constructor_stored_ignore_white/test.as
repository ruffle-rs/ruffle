trace("--- XML constructor stored ignoreWhite test ---");

// Put a stored value above XML.prototype in the prototype chain.
var storedPrototype = {ignoreWhite: true};
storedPrototype.__proto__ = XMLNode.prototype;

// Install a virtual accessor on XML.prototype that conflicts with the
// inherited stored value.
var xmlPrototype = {};
xmlPrototype.__proto__ = storedPrototype;

var ignoreWhiteGetterCalls = 0;
var getterInstalled = Object.prototype.addProperty.call(
    xmlPrototype,
    "ignoreWhite",
    function() {
        ignoreWhiteGetterCalls++;
        trace("XML.prototype.ignoreWhite getter called");
        return false;
    },
    null
);

trace("Getter installed: " + getterInstalled);

var originalXMLPrototype = XML.prototype;
XML.prototype = xmlPrototype;

// Does this use the stored value (true) or the virtual getter's false.
var xml = new XML("<root>   <child/>   </root>");

trace("XML.prototype.ignoreWhite getter calls: " + ignoreWhiteGetterCalls);
trace("Parsed child count: " + xml.firstChild.childNodes.length);
trace("First child node name: " + xml.firstChild.firstChild.nodeName);

XML.prototype = originalXMLPrototype;

trace("done");
