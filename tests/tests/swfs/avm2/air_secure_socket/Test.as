package
{
    import flash.display.Sprite;

    public class Test extends Sprite
    {
    }
}

import flash.events.Event;
import flash.events.IOErrorEvent;
import flash.events.ProgressEvent;
import flash.net.SecureSocket;
import flash.net.Socket;

// Sends one request to a web server over TLS, and traces the certificate
// status before and after.

var HOST:String = "example.com";
var answered:Boolean = false;

trace("isSupported = " + SecureSocket.isSupported);
var socket:SecureSocket = new SecureSocket();
trace("is a Socket = " + (socket is Socket));
trace("new: status = " + socket.serverCertificateStatus + " connected = " + socket.connected);

socket.addEventListener(Event.CONNECT, function(e:Event):void
{
    trace("connect: status = " + socket.serverCertificateStatus + " connected = " + socket.connected);
    socket.writeUTFBytes("HEAD / HTTP/1.0\r\nHost: " + HOST + "\r\n\r\n");
    socket.flush();
});
socket.addEventListener(ProgressEvent.SOCKET_DATA, function(e:ProgressEvent):void
{
    var text:String = socket.readUTFBytes(socket.bytesAvailable);
    if (!answered)
    {
        answered = true;
        trace("data: " + text.split("\r\n")[0].substr(0, 5));
    }
});
socket.addEventListener(Event.CLOSE, function(e:Event):void
{
    trace("close: status = " + socket.serverCertificateStatus + " connected = " + socket.connected);
});
socket.addEventListener(IOErrorEvent.IO_ERROR, function(e:IOErrorEvent):void
{
    trace("ioError: status = " + socket.serverCertificateStatus);
});
socket.connect(HOST, 443);
trace("after connect(): status = " + socket.serverCertificateStatus + " connected = " + socket.connected);
