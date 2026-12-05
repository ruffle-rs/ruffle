package
{
    import flash.display.Sprite;

    public class Test extends Sprite
    {
    }
}

import flash.desktop.NativeApplication;
import flash.net.DatagramSocket;
import flash.net.Socket;
import flash.utils.ByteArray;
import flash.utils.setTimeout;

// Two datagram sockets in one movie, talking over the loopback address, then the corners:
// what is thrown for which mistake, and what a socket reports in each state.

// The AIR runtime has no trace log. To capture the expected output, the test
// also sends it to a local collector when it runs as an installed application.
var output:String = "";

function log(line:String):void
{
    trace(line);
    output += line + "\n";
}

function done():void
{
    if (NativeApplication.nativeApplication.applicationID == "")
    {
        return;
    }
    var collector:Socket = new Socket();
    collector.addEventListener("connect", function(e:*):void
    {
        collector.writeUTFBytes(output + "TEST DONE\n");
        collector.flush();
    });
    collector.addEventListener("ioError", function(e:*):void {});
    collector.connect("127.0.0.1", 8012);
}

// A port the system picked is different every time.
function port(value:int):String
{
    return (value == 0 || (value >= 27311 && value <= 27315)) ? String(value) : "picked";
}

function state(label:String, socket:*):void
{
    log(label + ": bound=" + socket.bound + " connected=" + socket.connected + " localAddress=" + socket.localAddress
        + " localPort=" + port(socket.localPort) + " remoteAddress=" + socket.remoteAddress + " remotePort=" + socket.remotePort);
}

function attempt(label:String, run:Function):void
{
    try
    {
        var result:* = run();
        log(label + ": no error" + (result === undefined ? "" : ", " + result));
    }
    catch (e:Error)
    {
        // NOTE: The release runtime has no error messages, so only the type and ID are traced.
        log(label + ": " + e.name + " #" + e.errorID);
    }
}

function bytesOf(text:String):ByteArray
{
    var bytes:ByteArray = new ByteArray();
    bytes.writeUTFBytes(text);
    return bytes;
}

log("isSupported = " + DatagramSocket.isSupported);
var a:DatagramSocket = new DatagramSocket();
var b:DatagramSocket = new DatagramSocket();
state("a new", a);
var p:DatagramSocket = new DatagramSocket();
attempt("receive() before bind", function():* { p.receive(); });
state("after receive() before bind", p);
attempt("then bind()", function():* { p.bind(27315, "127.0.0.1"); });
state("after that bind()", p);
var q:DatagramSocket = new DatagramSocket();
attempt("send() before bind, no address", function():* { q.send(bytesOf("x")); });
attempt("send() before bind, with an address", function():* { q.send(bytesOf("x"), 0, 0, "127.0.0.1", 27399); });
state("after send() before bind", q);
attempt("a.bind()", function():* { a.bind(27311, "127.0.0.1"); });
state("a bound", a);
attempt("a.bind() again", function():* { a.bind(27313, "127.0.0.1"); });
state("a after binding again", a);
attempt("b.bind()", function():* { b.bind(27312, "127.0.0.1"); });
state("b bound", b);

var step:int = 0;
b.addEventListener("data", function(e:*):void
{
    var text:String = e.data.readUTFBytes(e.data.bytesAvailable);
    log("b got: type=" + e.type + " srcAddress=" + e.srcAddress + " srcPort=" + port(e.srcPort) + " dstAddress=" + e.dstAddress
        + " dstPort=" + e.dstPort + " length=" + e.data.length + " text=" + text);
    log("b event: " + String(e).replace("srcPort=" + e.srcPort, "srcPort=" + port(e.srcPort)));
    step++;
    if (step == 1)
    {
        // Part of a ByteArray: 3 bytes, starting at the second one.
        b.send(bytesOf("-reply-"), 1, 3, e.srcAddress, e.srcPort);
    }
});
a.addEventListener("data", function(e:*):void
{
    log("a got: srcPort=" + e.srcPort + " dstPort=" + e.dstPort + " position=" + e.data.position + " text=" + e.data.readUTFBytes(e.data.bytesAvailable));
    corners();
});
a.addEventListener("ioError", function(e:*):void { log("a ioError: " + e.text); });
b.addEventListener("ioError", function(e:*):void { log("b ioError: " + e.text); });
attempt("a.receive()", function():* { a.receive(); });
attempt("b.receive()", function():* { b.receive(); });
attempt("a.send()", function():* { a.send(bytesOf("hello"), 0, 0, "127.0.0.1", 27312); });

function corners():void
{
    attempt("send with offset past the end", function():* { a.send(bytesOf("abc"), 4, 0, "127.0.0.1", 27312); });
    attempt("send with length past the end", function():* { a.send(bytesOf("abc"), 1, 3, "127.0.0.1", 27312); });
    attempt("send with null bytes", function():* { a.send(null, 0, 0, "127.0.0.1", 27312); });
    attempt("send to a name, not an address", function():* { a.send(bytesOf("abc"), 0, 0, "localhost", 27312); });
    attempt("send to port 0", function():* { a.send(bytesOf("abc"), 0, 0, "127.0.0.1", 0); });
    attempt("send to port 70000", function():* { a.send(bytesOf("abc"), 0, 0, "127.0.0.1", 70000); });
    attempt("bind to port 70000", function():* { new DatagramSocket().bind(70000); });
    attempt("bind to a port in use", function():* { new DatagramSocket().bind(27312, "127.0.0.1"); });
    attempt("bind to a null address", function():* { new DatagramSocket().bind(0, null); });
    attempt("bind to nonsense", function():* { new DatagramSocket().bind(0, "nonsense"); });

    var c:DatagramSocket = new DatagramSocket();
    attempt("connect before bind", function():* { c.connect("127.0.0.1", 27312); });
    state("c connected", c);
    attempt("connected, send with an address", function():* { c.send(bytesOf("abc"), 0, 0, "127.0.0.1", 27312); });
    attempt("connected, send without one", function():* { c.send(bytesOf("from c")); });
    attempt("connect to port 0", function():* { new DatagramSocket().connect("127.0.0.1", 0); });
    attempt("connect to null", function():* { new DatagramSocket().connect(null, 5); });

    var d:DatagramSocket = new DatagramSocket();
    attempt("d.bind() to any port", function():* { d.bind(); });
    log("d bound to any port: bound=" + d.bound + " localAddress=" + d.localAddress + " port is " + (d.localPort > 1023 ? "above 1023" : String(d.localPort)));

    setTimeout(function():void
    {
        attempt("a.close()", function():* { a.close(); });
        state("a closed", a);
        attempt("a.close() again", function():* { a.close(); });
        attempt("a.send() after close", function():* { a.send(bytesOf("abc"), 0, 0, "127.0.0.1", 27312); });
        attempt("a.bind() after close", function():* { a.bind(27311, "127.0.0.1"); });
        attempt("a.receive() after close", function():* { a.receive(); });
        attempt("close the rest", function():* { b.close(); c.close(); d.close(); p.close(); });
        attempt("close one never bound", function():* { new DatagramSocket().close(); });
        done();
    }, 500);
}
