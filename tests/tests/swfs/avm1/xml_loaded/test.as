// Reads and writes `loaded` on XML objects, on other objects that inherit
// from XML.prototype, and on XML.prototype itself. Each `show` line says
// whether the object has its own `loaded`, and its type and value.

function show(label, o) {
    trace(label + ": own " + o.hasOwnProperty("loaded") + ", typeof " + typeof(o.loaded)
        + ", value " + o.loaded);
}

function enumerates(o, name) {
    // Returning from inside `for..in` would leave the remaining keys on the stack.
    var found = false;
    for (var k in o) {
        if (k == name) {
            found = true;
        }
    }

    return found;
}

function setAndShow(name, label, o, values) {
    trace("// " + label);
    for (var i = 0; i < values.length; i++) {
        o.loaded = values[i];
    }

    show(name, o);
}

function testBeforeFirstXml() {
    trace("// before any new XML");
    show("XML.prototype", XML.prototype);
    show("XMLNode.prototype", XMLNode.prototype);
    show("Object.prototype", Object.prototype);
    trace("XML.prototype status own " + XML.prototype.hasOwnProperty("status"));
    setAndShow("XML.prototype", "XML.prototype.loaded = 5", XML.prototype, [5]);
}

function testFirstXml() {
    a = new XML();

    trace("// after new XML");
    show("a", a);
    show("XML.prototype", XML.prototype);
    show("XMLNode.prototype", XMLNode.prototype);
    trace("XML.prototype status own " + XML.prototype.hasOwnProperty("status"));
    trace("a.__proto__ == XML.prototype: " + (a.__proto__ == XML.prototype));
    trace("XML.prototype enumerates loaded: " + enumerates(XML.prototype, "loaded"));
    trace("a enumerates loaded: " + enumerates(a, "loaded"));
}

function testSetter() {
    setAndShow("a", "a.loaded = 5", a, [5]);
    show("XML.prototype", XML.prototype);
    show("b (new XML)", new XML());

    setAndShow("a", "a.loaded = 0", a, [0]);
    setAndShow("a", "a.loaded = 'false'", a, ["false"]);
    setAndShow("a", "a.loaded = undefined", a, [undefined]);
    setAndShow("a", "a.loaded = null", a, [null]);
    setAndShow("a", "a.loaded = {}", a, [{}]);
    setAndShow("a", "a.loaded = false, then undefined", a, [false, undefined]);
    setAndShow("a", "a.loaded = true, then undefined", a, [true, undefined]);
    setAndShow("u", "u.loaded = undefined on a fresh XML", new XML(), [undefined]);
    setAndShow("a", "a.loaded = NaN", a, [NaN]);
    setAndShow("a", "a.loaded = ''", a, [""]);
    setAndShow("a", "a.loaded = true", a, [true]);

    trace("// delete a.loaded");
    trace("returned " + delete a.loaded);
    show("a", a);
}

function testOtherObjects() {
    setAndShow("n", "n.loaded = 5 on an XMLNode", new XMLNode(1, "n"), [5]);

    trace("// object with XML.prototype as __proto__");
    var o = {};
    o.__proto__ = XML.prototype;
    show("o", o);
    setAndShow("o", "o.loaded = 5", o, [5]);

    trace("// XML with custom __proto__");
    var c = new XML();
    var p = {};
    p.__proto__ = XML.prototype;
    c.__proto__ = p;
    c.loaded = 5;
    show("c", c);
    show("p", p);

    trace("// XML whose __proto__ is a plain object");
    var d = new XML();
    d.__proto__ = {};
    d.loaded = 5;
    show("d", d);
    d.__proto__ = XML.prototype;
    show("d (proto restored)", d);
}

function MyXML() {
}

function MyXML2() {
    super();
}

function testSubclasses() {
    trace("// subclass");
    MyXML.prototype = new XML();
    var m = new MyXML();
    show("m", m);
    show("MyXML.prototype", MyXML.prototype);
    m.loaded = 5;
    show("m", m);
    show("MyXML.prototype", MyXML.prototype);

    trace("// subclass calling super");
    MyXML2.prototype = new XML();
    setAndShow("m2", "m2.loaded = 5", new MyXML2(), [5]);
}

function testOwnProperty() {
    trace("// own loaded via addProperty on XML");
    var e = new XML();
    e.addProperty("loaded", function() {
        trace("e getter");

        return "g";
    }, function(v) {
        trace("e setter " + v);
    });
    show("e", e);
    e.loaded = 5;
}

function testPrototypeAttributes() {
    trace("// XML.prototype.loaded attributes");
    ASSetPropFlags(XML.prototype, null, 0, 1);
    trace("XML.prototype enumerates loaded after unhide: " + enumerates(XML.prototype, "loaded"));
    var f = new XML();
    f.loaded = true;
    trace("returned " + delete XML.prototype.loaded);
    show("XML.prototype", XML.prototype);
    show("f", f);
    var g = new XML();
    show("g (new XML after delete)", g);
    show("XML.prototype", XML.prototype);
    g.loaded = 5;
    show("g", g);
}

var a;

testBeforeFirstXml();
testFirstXml();
testSetter();
testOtherObjects();
testSubclasses();
testOwnProperty();
testPrototypeAttributes();

trace("// Done");
