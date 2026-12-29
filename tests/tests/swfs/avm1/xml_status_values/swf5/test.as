// Tests XML.status after parsing various malformed documents.
//
// Traces the status together with the parsed document, as a part of the
// document may be available even when parsing fails.
var cases = [
    // CDATA
    "<![CDATA[", "<a><![CDATA[text", "<a><![CDATA[text]", "<a><![CDATA[text]]", "<a><![CDATA[text]]></a>",
    "<a><![CDATA[a]]><![CDATA[b", "<![CDATA[text]]>", "<a><![cdata[text]]></a>", "<a><![CDATA [text]]></a>",
    // Declaration
    "<?xml", "<?xml ", "<?xml?", "<?xml?>", "<?xml version='1.0'", "<?xml version='1.0'?", "<?xml version='1.0'?>",
    "<?xml version='1.0'><a/>", "<?xml version='1.0'?><a/>", "<a/><?xml version='1.0'?>", "<?xml encoding='a'?>",
    "<?xml version='1.0'?><?xml version='1.1'?>", "<?XML version='1.0'?>", " <?xml version='1.0'?>",
    // Processing instructions
    "<?", "<??>", "<?>", "<?a", "<?a?>", "<?a b?>", "<a><?b c?></a>", "<a><?b c</a>",
    // Doctype
    "<!DOCTYPE", "<!DOCTYPE a", "<!DOCTYPE a>", "<!DOCTYPE a [", "<!DOCTYPE a [<!ELEMENT a ANY>", "<!DOCTYPE a [<!ELEMENT a ANY>]>",
    "<!doctype a>", "<!DOCTYPE>", "<a><!DOCTYPE b></a>", "<!DOCTYPE a><!DOCTYPE b>",
    // Comments
    "<!--", "<!-- a", "<!-- a -", "<!-- a --", "<!-- a -->", "<a><!-- b", "<!-->", "<!--->", "<!---->", "<!-- a -- b -->",
    // Other declarations
    "<!", "<!>", "<!a", "<!a>", "<![", "<![a]>", "<!-a-->",
    // Elements
    "<", "< ", "<>", "</>", "</", "</a", "<a", "<a ", "<a/", "<a/>", "<a />", "<a / >", "<a//>", "< a/>", "<a></a", "<a></a >",
    "<a></ a>", "<a<b/>", "<a><", "<a>b<", "<a>></a>", "<1/>", "<a:b/>", "<:/>", "a>b", "<a></a b>",
    // Attributes
    "<a b", "<a b/>", "<a b=", "<a b=/>", "<a b=c/>", "<a b='", "<a b='c", "<a b='c/>", "<a b='c'", "<a b='c'/>", "<a b=\"c'/>",
    "<a b='c'd='e'/>", "<a b='c' b='d'/>", "<a b='c' B='d'/>", "<a b='<'/>", "<a b='>'/>", "<a ='b'/>", "<a 'b'/>", "<a b = 'c'/>",
    "<a b=''/>", "<a b='c'/ >", "<a b c='d'/>", "<a b='c\"/>", "<a b='c'></a b='c'>",
    // Entities
    "<a>&</a>", "<a>&;</a>", "<a>&amp</a>", "<a>&foo;</a>", "<a b='&'/>", "<a b='&foo;'/>", "<a b='&amp'/>", "<a>&#;</a>",
    // Text and whitespace
    "", " ", "text", "text<a/>", "<a/>text", "\n<a>\n</a>\n"
];

for (var i = 0; i < cases.length; i++) {
    var document = new XML(cases[i]);
    trace(quote(cases[i]) + ": " + document.status + ", " + quote(document.toString()) + dump(document));
}

function quote(string) {
    return "[" + string.split("\n").join("\\n") + "]";
}

// Shows how the document is divided into nodes
function dump(node) {
    if (node.childNodes.length == 0) {
        return "";
    }
    var kinds = [];
    for (var i = 0; i < node.childNodes.length; i++) {
        var child = node.childNodes[i];
        if (typeof child != "object") {
            kinds.push(typeof child);
            continue;
        }
        kinds.push((child.nodeName == null ? child.nodeType : child.nodeName) + dump(child));
    }
    return "(" + kinds.join(", ") + ")";
}

trace("// status property");
var document = new XML();
trace(typeof document.status + " " + document.status);
if (typeof document.hasOwnProperty == "function") {
    trace("own: " + document.hasOwnProperty("status") + ", prototype: " + XML.prototype.hasOwnProperty("status"));
}
document.parseXML("<a>");
trace("after malformed: " + document.status);
document.parseXML("<a/>");
trace("after well-formed: " + document.status);
document.parseXML("<a>");
document.parseXML();
trace("after no argument: " + document.status);
document.parseXML("<a>");
document.parseXML(undefined);
trace("after undefined: " + document.status + " " + document);
document.parseXML(null);
trace("after null: " + document.status + " " + document);
document.parseXML(5);
trace("after number: " + document.status + " " + document);
document.status = 5;
trace("after setting to 5: " + document.status);
document.status = "7.9";
trace("after setting to \"7.9\": " + typeof document.status + " " + document.status);
document.status = undefined;
trace("after setting to undefined: " + typeof document.status + " " + document.status);
document.parseXML("<a>");
trace("after malformed: " + typeof document.status + " " + document.status);
trace("deleted: " + delete document.status + ", " + document.status);
document.parseXML("</a>");
trace("after malformed: " + document.status);
