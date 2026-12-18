var nc = new NetConnection();
nc.connect(null);

var ns = new NetStream(nc);
var played_alpha = false;
ns.onStatus = function(infoObject) {
    trace(infoObject.code);
    if (infoObject.code == "NetStream.Play.Stop" && !played_alpha) {
        played_alpha = true;
        trace("Playing VP6 alpha video");
        ns.play("test_alpha.flv");
    }
};

trace("Playing VP6 video");
ns.play("test.flv");
