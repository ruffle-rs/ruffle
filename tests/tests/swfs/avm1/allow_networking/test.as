function check(name, f) {
    trace("TEST: " + name);
    try {
        var result = f();
        trace("return: " + result);
    } catch (error) {
        trace(error);
    }
    trace("END");
}

// allowNetworking="internal"

check("getURL", function() {
    return getURL("https://example.com/", "_blank");
});

check("fscommand", function() {
    return fscommand("test", "argument");
});

check("MovieClip.getURL", function() {
    return _root.getURL("https://example.com/", "_blank");
});

// TODO: Exercise ExternalInterface.call and addCallback with a browser host in the test runner.

// allowNetworking="none"

check("LoadVars.send", function() {
    var vars = new LoadVars();
    return vars.send("https://example.com/", "_blank", "POST");
});

check("LoadVars.load", function() {
    var vars = new LoadVars();
    return vars.load("http://example1.com");
});

check("LoadVars.sendAndLoad", function() {
    var vars = new LoadVars();
    vars.probe = "test";
    return vars.sendAndLoad("http://example2.com", new LoadVars(), "POST");
});

check("XML.load", function() {
    var xml = new XML();
    return xml.load("http://example3.com");
});

check("MovieClipLoader.loadClip", function() {
    var loader = new MovieClipLoader();
    var target = _root.createEmptyMovieClip("target", 1);
    return loader.loadClip("http://example4.com", target);
});

check("Sound.loadSound", function() {
    var sound = new Sound();
    return sound.loadSound("http://example5.com", false);
});

check("XMLSocket.connect", function() {
    var socket = new XMLSocket();
    return socket.connect("localhost", 8000);
});

check("NetConnection.connect(null)", function() {
    var connection = new NetConnection();
    return connection.connect(null);
});

check("NetConnection.connect(url)", function() {
    var connection = new NetConnection();
    return connection.connect("https://example.com/");
});

check("SharedObject.getLocal", function() {
    return SharedObject.getLocal("Test");
});

check("loadMovie", function() {
    var target = _root.createEmptyMovieClip("globalMovie", 2);
    return loadMovie("http://example.com/global-movie.swf", target);
});

check("loadMovieNum", function() {
    return loadMovieNum("http://example.com/level-movie.swf", 1);
});

check("MovieClip.loadMovie", function() {
    var target = _root.createEmptyMovieClip("methodMovie", 3);
    return target.loadMovie("http://example.com/method-movie.swf");
});

check("loadVariables", function() {
    var target = _root.createEmptyMovieClip("globalVars", 4);
    return loadVariables("http://example.com/global-vars.txt", target);
});

check("loadVariablesNum", function() {
    return loadVariablesNum("http://example.com/level-vars.txt", 0);
});

check("MovieClip.loadVariables", function() {
    var target = _root.createEmptyMovieClip("methodVars", 5);
    return target.loadVariables("http://example.com/method-vars.txt");
});

check("LocalConnection.connect", function() {
    var connection = new LocalConnection();
    var connected = connection.connect("allowNetworkingTest");
    connection.close();
    return connected;
});

check("LocalConnection.send", function() {
    var connection = new LocalConnection();
    return connection.send("allowNetworkingTest", "probe");
});

check("NetStream.play", function() {
    var connection = new NetConnection();
    connection.connect(null);
    var stream = new NetStream(connection);
    return stream.play("http://example.com/video.flv");
});

check("System.security.loadPolicyFile", function() {
    return System.security.loadPolicyFile("http://example.com/crossdomain.xml");
});

check("SharedObject.getRemote", function() {
    return SharedObject.getRemote("Test", "rtmp://example.com/test");
});

check("XML.send", function() {
    var xml = new XML("<probe/>");
    return xml.send("http://example.com/xml-send", "_blank");
});

check("XML.sendAndLoad", function() {
    var xml = new XML("<probe/>");
    return xml.sendAndLoad("http://example.com/xml-load", new XML());
});

check("TextField.htmlText img", function() {
    _root.createTextField("imageField", 6, 0, 0, 100, 100);
    _root.imageField.html = true;
    _root.imageField.htmlText = '<img src="http://example.com/image.png">';
});

// TODO: Verify FileReference.download, browse, and upload with a user gesture and file dialogs.
