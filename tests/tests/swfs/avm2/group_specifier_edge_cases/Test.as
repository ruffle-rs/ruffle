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

// Addresses and ports.
var encode:Function = GroupSpecifier.encodeIPMulticastAddressSpec;
attempt("ipv4 in ipv6", function():* { return encode("::ffff:1.2.3.4", 30000); });
attempt("ipv4 in ipv6, joined", function():* { return encode("[::ffff:1.2.3.4]:30000"); });
attempt("ipv4 in ipv6, upper case", function():* { return encode("::FFFF:1.2.3.4", 30000); });
attempt("ipv4 in ipv6, prefix", function():* { return encode("64:ff9b::192.0.2.1", 30000); });
attempt("ipv4 in ipv6, no prefix", function():* { return encode("::1.2.3.4", 30000); });
attempt("ipv4 in ipv6 as source", function():* { return encode("ff02::1", 30000, "::ffff:1.2.3.4"); });
attempt("ipv4 part over 255", function():* { return encode("256.1.1.1", 30000); });
attempt("ipv4 part over 255 in ipv6", function():* { return encode("::ffff:256.2.3.4", 30000); });
attempt("ipv4 with leading zeros", function():* { return encode("001.002.003.004", 30000); });
attempt("ipv4 with three parts", function():* { return encode("1.2.3", 30000); });
attempt("ipv6 with two ::", function():* { return encode("1::2::3", 30000); });
attempt("ipv6 all zero", function():* { return encode("::", 30000); });
attempt("ipv6 full", function():* { return encode("1:2:3:4:5:6:7:8", 30000); });
attempt("ipv6 too long", function():* { return encode("1:2:3:4:5:6:7:8:9", 30000); });
attempt("spaces around address", function():* { return encode(" 1.2.3.4 ", 30000); });
attempt("spaces around ipv6", function():* { return encode(" ::1 ", 30000); });
attempt("host name", function():* { return encode("localhost", 30000); });
for each (var port:* in [0, 255, 256, 65535, 65536, -1, -255, -256, 1.5, 2.9, -0.5, "", "abc", "80abc", " 80", "0x10", "1e3", NaN, true]) {
    attempt("port " + port, function():* { return encode("1.2.3.4", port); });
}

trace("TEST DONE");
