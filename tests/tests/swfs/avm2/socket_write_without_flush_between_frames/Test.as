package
{
    import flash.display.Sprite;

    public class Test extends Sprite
    {
    }
}

import flash.display.Shape;
import flash.events.Event;
import flash.events.ProgressEvent;
import flash.events.TimerEvent;
import flash.net.Socket;
import flash.utils.Timer;

// NOTE: flush() is never called. Flash Player sends what was written once it
// has run a frame or a timer, so writes from timers between frames are not
// held until the next frame. Each frame writes, and so do two timers that the
// frame starts. The server echoes each chunk it receives in <>, so each line
// traced is one chunk that was sent. Each write ends in a zero byte, so that
// mocket can tell them apart.
var socket:Socket = new Socket();
var ticker:Shape = new Shape();
var frame:int = 0;
var writes:int = 0;
var early:Timer = new Timer(Math.round(1000 / 2 * 0.3), 1);
var late:Timer = new Timer(Math.round(1000 / 2 * 0.6), 1);

function write(kind:String):void
{
    writes++;
    socket.writeUTFBytes("[f" + frame + kind + writes + "]");
    socket.writeByte(0);
}

function onFrame(event:Event):void
{
    frame++;
    if (frame == 4)
    {
        // A frame without writes, so that the last echoes arrive before the socket closes.
        return;
    }
    if (frame > 4)
    {
        ticker.removeEventListener(Event.ENTER_FRAME, onFrame);
        socket.close();
        trace("closed");
        return;
    }
    write("e");
    early.reset();
    early.start();
    late.reset();
    late.start();
}

early.addEventListener(TimerEvent.TIMER, function(event:TimerEvent):void
{
    write("t");
});

late.addEventListener(TimerEvent.TIMER, function(event:TimerEvent):void
{
    write("t");
});

socket.addEventListener(Event.CONNECT, function(event:Event):void
{
    trace("connect");
    ticker.addEventListener(Event.ENTER_FRAME, onFrame);
});

socket.addEventListener(ProgressEvent.SOCKET_DATA, function(event:ProgressEvent):void
{
    trace(socket.readUTFBytes(socket.bytesAvailable));
});

socket.connect("localhost", 8001);
