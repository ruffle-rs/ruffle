package
{
    import flash.display.Sprite;

    public class Test extends Sprite
    {
    }
}

import flash.net.GroupSpecifier;

// The specifier written for each setting on its own, for some pairs of settings,
// and for a few names.
var FLAGS:Array = ["multicastEnabled", "objectReplicationEnabled", "postingEnabled", "routingEnabled",
    "serverChannelEnabled", "ipMulticastMemberUpdatesEnabled", "peerToPeerDisabled"];

function show(label:String, spec:*):void
{
    trace(label + ": " + spec.groupspecWithAuthorizations());
    var without:String = spec.groupspecWithoutAuthorizations();
    if (without != spec.groupspecWithAuthorizations())
    {
        trace(label + " (without): " + without);
    }
    if (spec.toString() != spec.groupspecWithAuthorizations())
    {
        trace(label + " (toString): " + spec.toString());
    }
}

var spec:* = new GroupSpecifier("a");
var defaults:Array = [];
for each (var flag:String in FLAGS)
{
    defaults.push(flag + "=" + spec[flag]);
}
trace("defaults: " + defaults.join(", "));
show("name a", spec);
show("name ab", new GroupSpecifier("ab"));
show("name of 200", new GroupSpecifier(new Array(201).join("x")));
show("name with accents", new GroupSpecifier("hé 世"));

for each (flag in FLAGS)
{
    spec = new GroupSpecifier("a");
    spec[flag] = true;
    show(flag, spec);
}

for (var i:int = 0; i < FLAGS.length; i++)
{
    for (var j:int = i + 1; j < FLAGS.length; j++)
    {
        spec = new GroupSpecifier("a");
        spec[FLAGS[i]] = true;
        spec[FLAGS[j]] = true;
        show(FLAGS[i] + " + " + FLAGS[j], spec);
    }
}

spec = new GroupSpecifier("a");
for each (flag in FLAGS)
{
    spec[flag] = true;
}
show("all", spec);

// Four settings at once, set in two different orders.
spec = new GroupSpecifier("room");
spec.serverChannelEnabled = true;
spec.routingEnabled = true;
spec.ipMulticastMemberUpdatesEnabled = true;
spec.postingEnabled = true;
show("game order", spec);
spec = new GroupSpecifier("room");
spec.postingEnabled = true;
spec.ipMulticastMemberUpdatesEnabled = true;
spec.routingEnabled = true;
spec.serverChannelEnabled = true;
show("other order", spec);

// Set, then cleared.
spec = new GroupSpecifier("a");
spec.postingEnabled = true;
spec.postingEnabled = false;
show("set then cleared", spec);

// Passwords and addresses.
spec = new GroupSpecifier("a");
spec.postingEnabled = true;
spec.setPostingPassword("secret");
show("posting password", spec);
spec = new GroupSpecifier("a");
spec.multicastEnabled = true;
spec.setPublishPassword("secret");
show("publish password", spec);
spec = new GroupSpecifier("a");
spec.setPostingPassword("secret", "salt");
show("posting password with salt", spec);
spec = new GroupSpecifier("a");
spec.addIPMulticastAddress("224.0.0.254:30000");
show("multicast address", spec);
spec = new GroupSpecifier("a");
spec.addIPMulticastAddress("224.0.0.254", 30000, "10.0.0.1");
show("multicast address with source", spec);
spec = new GroupSpecifier("a");
spec.addBootstrapPeer("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef");
show("bootstrap peer", spec);

try
{
    new GroupSpecifier("");
    trace("empty name: accepted");
}
catch (e:Error)
{
    trace("empty name: " + e.errorID + " " + e.name);
}
try
{
    new GroupSpecifier(null);
    trace("null name: accepted");
}
catch (e:Error)
{
    trace("null name: " + e.errorID + " " + e.name);
}

trace("encodePostingAuthorization: " + GroupSpecifier.encodePostingAuthorization("secret"));
trace("encodePublishAuthorization: " + GroupSpecifier.encodePublishAuthorization("secret"));
trace("encodeIPMulticastAddressSpec: " + GroupSpecifier.encodeIPMulticastAddressSpec("224.0.0.254", 30000));
trace("encodeBootstrapPeerIDSpec: " + GroupSpecifier.encodeBootstrapPeerIDSpec("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"));
trace("maxSupportedGroupspecVersion: " + GroupSpecifier.maxSupportedGroupspecVersion);
spec = new GroupSpecifier("a");
trace("minGroupspecVersion: " + spec.minGroupspecVersion);
spec.minGroupspecVersion = 1;
show("version 1", spec);

trace("TEST DONE");
