package
{
    import flash.display.Sprite;

    public class Test extends Sprite
    {
    }
}

import flash.events.Event;
import flash.events.ProgressEvent;
import flash.net.Socket;

// NOTE: flush() is never called. Flash Player sends the data anyway.
// Each message ends in a zero byte, so that mocket can tell them apart.
var socket:Socket = new Socket();
var answers:int = 0;

socket.addEventListener(Event.CONNECT, function(event:Event):void
{
    trace("connect");
    socket.writeUTFBytes("first");
    socket.writeByte(0);
    trace("wrote first");
});

socket.addEventListener(ProgressEvent.SOCKET_DATA, function(event:ProgressEvent):void
{
    trace("data: " + socket.readUTFBytes(socket.bytesAvailable));
    answers++;
    if (answers == 1)
    {
        socket.writeUTFBytes("second");
        socket.writeByte(0);
        trace("wrote second");
    }
    else
    {
        socket.close();
        trace("closed");
    }
});

socket.connect("localhost", 8001);
