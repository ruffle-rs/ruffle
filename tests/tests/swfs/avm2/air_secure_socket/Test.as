package
{
    import flash.display.Sprite;

    public class Test extends Sprite
    {
    }
}

import flash.desktop.NativeApplication;
import flash.events.Event;
import flash.events.IOErrorEvent;
import flash.events.ProgressEvent;
import flash.net.SecureSocket;
import flash.net.Socket;

// Sends one request to a web server over TLS, and traces the certificate
// status before and after.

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

var HOST:String = "example.com";
var answered:Boolean = false;

log("isSupported = " + SecureSocket.isSupported);
var socket:SecureSocket = new SecureSocket();
log("is a Socket = " + (socket is Socket));
log("new: status = " + socket.serverCertificateStatus + " connected = " + socket.connected);

socket.addEventListener(Event.CONNECT, function(e:Event):void
{
    log("connect: status = " + socket.serverCertificateStatus + " connected = " + socket.connected);
    socket.writeUTFBytes("HEAD / HTTP/1.0\r\nHost: " + HOST + "\r\n\r\n");
    socket.flush();
});
socket.addEventListener(ProgressEvent.SOCKET_DATA, function(e:ProgressEvent):void
{
    var text:String = socket.readUTFBytes(socket.bytesAvailable);
    if (!answered)
    {
        answered = true;
        log("data: " + text.split("\r\n")[0].substr(0, 5));
    }
});
socket.addEventListener(Event.CLOSE, function(e:Event):void
{
    log("close: status = " + socket.serverCertificateStatus + " connected = " + socket.connected);
    done();
});
socket.addEventListener(IOErrorEvent.IO_ERROR, function(e:IOErrorEvent):void
{
    log("ioError: status = " + socket.serverCertificateStatus);
    done();
});
socket.connect(HOST, 443);
log("after connect(): status = " + socket.serverCertificateStatus + " connected = " + socket.connected);
