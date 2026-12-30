var cases = [
    "A &amp; &#39; B",
    "&amp;&lt;&gt;&quot;&apos;",
    "é&amp;ř&",
    "A & &thing; B",
    "A &&thing; B",
    "A &&&thing; B",
    "A &&amp; B",
    "A &amp;&amp; B",
    "& &amp;",
    "&&&amp;&",
    "a & b",
    "&unknown;",
    "&;",
    "&amp",
    "&amp;;",
    "a;&lt;b&",
    "x&&y=z,&a;b&"
];

for (var i = 0; i < cases.length; i++) {
    var input = cases[i];
    var text = new XML("<data>" + input + "</data>");
    var attribute = new XML("<data label=\"" + input + "\"/>");

    trace("Input: " + input);
    trace("Text: " + text.firstChild.firstChild.nodeValue);
    trace("Attribute: " + attribute.firstChild.attributes.label);
    trace("");
}

trace("Done");
