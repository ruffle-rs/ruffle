function arg(name, value) {
    return { toString: function() {
        trace("toString: " + name);
        return value;
    }};
}

var xml = new XML("<original/>");
xml.toString = function() {
    trace("serialize");
    return "a=1&b=2";
};
xml.addProperty("contentType", function() {
    trace("contentType");
    return "application/x-www-form-urlencoded";
}, null);

trace("# send GET");
trace("send() = " + xml.send(arg("url", "send.txt"), arg("window", "_blank"), arg("method", "GET")));

trace("# sendAndLoad get");
trace("sendAndLoad() = " + xml.sendAndLoad(arg("url", "get.txt"), new XML(), arg("method", "get")));

trace("# sendAndLoad POST");
trace("sendAndLoad() = " + xml.sendAndLoad(arg("url", "post.txt"), new XML(), arg("method", "POST")));

trace("# sendAndLoad POST with null target");
trace("sendAndLoad() = " + xml.sendAndLoad(arg("url", "invalid.txt"), null, arg("method", "POST")));
