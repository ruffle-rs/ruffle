package
{
    import flash.display.Sprite;

    public class Test extends Sprite
    {
    }
}

import flash.net.ServerSocket;
import flash.net.Socket;
import flash.utils.ByteArray;
import flash.utils.setTimeout;

// A listening socket and a client in one movie, over the loopback address, then the corners:
// what is thrown for which mistake, and what a socket reports in each state.

function state(label:String, server:*):void
{
    trace(label + ": bound=" + server.bound + " listening=" + server.listening + " localAddress=" + server.localAddress
        + " localPort=" + (server.localPort > 1023 && server.localPort != 27331 ? "(any)" : server.localPort));
}

function attempt(label:String, run:Function):void
{
    try
    {
        var result:* = run();
        trace(label + ": no error" + (result === undefined ? "" : ", " + result));
    }
    catch (e:Error)
    {
        // NOTE: The release runtime has no error messages, so only the type and ID are traced.
        trace(label + ": " + e.name + " #" + e.errorID);
    }
}

trace("isSupported = " + ServerSocket.isSupported);
var server:ServerSocket = new ServerSocket();
state("new", server);
var early:ServerSocket = new ServerSocket();
attempt("listen() before bind", function():* { early.listen(); });
state("after listen() before bind", early);
attempt("bind()", function():* { server.bind(27331, "127.0.0.1"); });
state("bound", server);
attempt("bind() again", function():* { server.bind(27332, "127.0.0.1"); });
attempt("bind to a port in use", function():* { new ServerSocket().bind(27331, "127.0.0.1"); });
attempt("bind to port 70000", function():* { new ServerSocket().bind(70000); });
attempt("bind to nonsense", function():* { new ServerSocket().bind(0, "nonsense"); });
attempt("bind to a null address", function():* { new ServerSocket().bind(0, null); });
var any:ServerSocket = new ServerSocket();
attempt("bind to any port", function():* { any.bind(); });
state("bound to any port", any);
attempt("listen()", function():* { server.listen(); });
state("listening", server);
attempt("listen() again", function():* { server.listen(); });
attempt("listen(-1)", function():* { any.listen(-1); });
attempt("listen(5)", function():* { any.listen(5); });

var accepted:Socket = null;
server.addEventListener("connect", function(e:*):void
{
    accepted = e.socket;
    trace("server connect: type=" + e.type + " socket is Socket=" + (e.socket is Socket) + " connected=" + accepted.connected
        + " remoteAddress=" + accepted.remoteAddress + " localAddress=" + accepted.localAddress + " localPort=" + accepted.localPort
        + " remotePort is the client's=" + (accepted.remotePort == client.localPort));
    trace("server event: " + String(e).replace(/socket=\[object Socket\]/, "socket=[Socket]"));
    accepted.addEventListener("socketData", function(d:*):void
    {
        var text:String = accepted.readUTFBytes(accepted.bytesAvailable);
        trace("server got: " + text);
        accepted.writeUTFBytes("reply to " + text);
        accepted.flush();
    });
    accepted.addEventListener("close", function(c:*):void
    {
        trace("server side: client closed, connected=" + accepted.connected);
        finish();
    });
});
server.addEventListener("close", function(e:*):void { trace("server close event"); });

var client:Socket = new Socket();
client.addEventListener("connect", function(e:*):void
{
    trace("client connect: remoteAddress=" + client.remoteAddress + " remotePort=" + client.remotePort);
    client.writeUTFBytes("hello");
    client.flush();
});
client.addEventListener("socketData", function(e:*):void
{
    trace("client got: " + client.readUTFBytes(client.bytesAvailable));
    client.close();
    trace("client closed");
});
client.addEventListener("ioError", function(e:*):void { trace("client ioError"); });
client.connect("127.0.0.1", 27331);

var finished:Boolean = false;
function finish():void
{
    if (finished)
    {
        return;
    }
    finished = true;
    attempt("server.close()", function():* { server.close(); });
    state("closed", server);
    attempt("close() again", function():* { server.close(); });
    attempt("bind() after close", function():* { server.bind(27333, "127.0.0.1"); });
    attempt("listen() after close", function():* { server.listen(); });
    attempt("close one never bound", function():* { new ServerSocket().close(); });
    attempt("close the others", function():* { any.close(); early.close(); });
    // Nothing is listening on that port any more.
    var late:Socket = new Socket();
    late.addEventListener("connect", function(e:*):void { trace("late client: connected (unexpected)"); });
    late.addEventListener("ioError", function(e:*):void { trace("late client: ioError"); });
    late.connect("127.0.0.1", 27331);
}
