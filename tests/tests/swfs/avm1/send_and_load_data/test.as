var url = "http://localhost:8000/send?debug-success";
var urlWithoutQuery = "http://localhost:8000/send";

var xml = new XML("<request a=\"1\">two words</request>");

var overriddenXml = new XML("<request/>");
overriddenXml.toString = function() {
    return "<overridden/>";
};

var vars = new LoadVars();
vars.a = "1";
vars.b = "two words";
vars.c = "x&y=z";

var overriddenVars = new LoadVars();
overriddenVars.a = "1";
overriddenVars.toString = function() {
    return "custom=1";
};

var cases = [
    {name: "XML", send: function(target) { return xml.sendAndLoad(url, target); }},
    {name: "overridden XML", send: function(target) { return overriddenXml.sendAndLoad(url, target); }},
    {name: "LoadVars POST", send: function(target) { return vars.sendAndLoad(url, target, "POST"); }},
    {name: "LoadVars GET", send: function(target) { return vars.sendAndLoad(urlWithoutQuery, target, "GET"); }},
    {name: "overridden LoadVars", send: function(target) { return overriddenVars.sendAndLoad(url, target, "POST"); }}
];

var index = 0;

function sendNext() {
    if (index == cases.length) {
        trace("Done");
        return;
    }

    var name = cases[index].name;
    var send = cases[index].send;
    index++;

    var target = new LoadVars();
    target.onData = function(src) {
        trace(name + ": onData(" + src + ")");
        sendNext();
    };

    trace(name + ": returned " + send(target));
}

sendNext();
