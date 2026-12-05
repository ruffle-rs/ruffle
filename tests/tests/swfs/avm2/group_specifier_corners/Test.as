package
{
    import flash.display.Sprite;

    public class Test extends Sprite
    {
    }
}

import flash.net.GroupSpecifier;

// Edge cases: several passwords and addresses at once and the order they are written in,
// clearing them, the older specifier version, and the errors that are thrown.
var PEER_A:String = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
var PEER_B:String = "ffeeddccbbaa99887766554433221100ffeeddccbbaa99887766554433221100";

function show(label:String, spec:*):void
{
    trace(label + ": " + spec.groupspecWithAuthorizations());
    trace(label + " (without): " + spec.groupspecWithoutAuthorizations());
    trace(label + " (authorizations): " + spec.authorizations());
}

function attempt(label:String, run:Function):void
{
    try
    {
        var result:* = run();
        trace(label + ": no error, " + result);
    }
    catch (e:Error)
    {
        trace(label + ": " + e.name + " #" + e.errorID + ": " + e.message);
    }
}

var spec:* = new GroupSpecifier("a");
spec.setPostingPassword("post");
spec.setPublishPassword("pub");
show("posting then publish", spec);

spec = new GroupSpecifier("a");
spec.setPublishPassword("pub");
spec.setPostingPassword("post");
show("publish then posting", spec);

spec = new GroupSpecifier("a");
spec.setPostingPassword("post", "s1");
spec.setPublishPassword("pub", "s2");
spec.multicastEnabled = true;
spec.postingEnabled = true;
spec.ipMulticastMemberUpdatesEnabled = true;
spec.addIPMulticastAddress("224.0.0.254:30000");
spec.addBootstrapPeer(PEER_A);
show("everything", spec);

spec = new GroupSpecifier("a");
spec.addBootstrapPeer(PEER_A);
spec.addIPMulticastAddress("224.0.0.254:30000");
spec.addBootstrapPeer(PEER_B);
spec.addIPMulticastAddress("224.0.0.1", 1234);
spec.setPostingPassword("post");
show("mixed additions", spec);

spec = new GroupSpecifier("a");
spec.setPostingPassword("post");
spec.setPostingPassword(null);
show("password cleared with null", spec);
spec = new GroupSpecifier("a");
spec.setPostingPassword("post");
spec.setPostingPassword("");
show("password set to empty", spec);
spec = new GroupSpecifier("a");
spec.setPostingPassword("post", "");
show("empty salt", spec);

spec = new GroupSpecifier("a");
spec.addIPMulticastAddress("[ff02::1]:30000");
show("ipv6 multicast", spec);
spec = new GroupSpecifier("a");
spec.addIPMulticastAddress("224.0.0.254", "30000");
show("port as text", spec);

spec = new GroupSpecifier("a");
spec.minGroupspecVersion = 1;
spec.postingEnabled = true;
spec.serverChannelEnabled = true;
spec.ipMulticastMemberUpdatesEnabled = true;
spec.setPostingPassword("post");
show("version 1 with settings", spec);
attempt("version 3", function():* { var s:* = new GroupSpecifier("a"); s.minGroupspecVersion = 3; return s.toString(); });
attempt("version 0", function():* { var s:* = new GroupSpecifier("a"); s.minGroupspecVersion = 0; return s.toString(); });

spec = new GroupSpecifier("a");
spec.makeUnique();
var unique:String = spec.toString();
trace("makeUnique: " + unique.length + " chars, starts " + unique.substr(0, 18) + ", ends " + unique.substr(unique.length - 2));
var second:* = new GroupSpecifier("a");
second.makeUnique();
trace("makeUnique twice differs: " + (second.toString() != unique));

attempt("empty name", function():* { return new GroupSpecifier(""); });
attempt("null name", function():* { return new GroupSpecifier(null); });
attempt("no arguments", function():* { return new GroupSpecifier(); });
attempt("bad multicast address", function():* { var s:* = new GroupSpecifier("a"); s.addIPMulticastAddress("nonsense"); return s.toString(); });
attempt("multicast without port", function():* { var s:* = new GroupSpecifier("a"); s.addIPMulticastAddress("224.0.0.254"); return s.toString(); });
attempt("short peer id", function():* { var s:* = new GroupSpecifier("a"); s.addBootstrapPeer("abcd"); return s.toString(); });
attempt("peer id not hex", function():* { var s:* = new GroupSpecifier("a"); s.addBootstrapPeer("zz23456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"); return s.toString(); });
attempt("encodePostingAuthorization(null)", function():* { return GroupSpecifier.encodePostingAuthorization(null); });
attempt("encodePostingAuthorization empty", function():* { return GroupSpecifier.encodePostingAuthorization(""); });
attempt("encodeIPMulticastAddressSpec with source", function():* { return GroupSpecifier.encodeIPMulticastAddressSpec("224.0.0.254", 30000, "10.0.0.1"); });
attempt("encodeIPMulticastAddressSpec joined", function():* { return GroupSpecifier.encodeIPMulticastAddressSpec("224.0.0.254:30000"); });
attempt("upper case peer id", function():* { return GroupSpecifier.encodeBootstrapPeerIDSpec("0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF"); });

trace("TEST DONE");
