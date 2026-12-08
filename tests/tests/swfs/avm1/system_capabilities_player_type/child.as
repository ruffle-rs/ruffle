// Traces System.capabilities.playerType and the PT entry of serverString.

trace("playerType: " + System.capabilities.playerType);

var entries = System.capabilities.serverString.split("&");
for (var i = 0; i < entries.length; i++) {
    if (entries[i].indexOf("PT=") == 0) {
        trace("serverString " + entries[i]);
    }
}
