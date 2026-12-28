package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.ProgressEvent;
    import flash.net.Socket;
    import flash.utils.setTimeout;

    // Writes to a socket from different places without calling flush().
    // The server answers each message with its text in <>.
    // Messages end in a zero byte, which is where mocket stops reading.
    // The answers are traced at the end, by the frame they arrived in.
    [SWF(frameRate="2")]
    public class Test extends Sprite {
        private var socket:Socket = new Socket();
        private var frame:int = 0;
        private var framesSinceConnect:int = 0;
        private var received:Array = ["", "", ""];

        public function Test() {
            socket.addEventListener(Event.CONNECT, onConnect);
            socket.addEventListener(Event.CONNECT, onConnectSecond);
            socket.addEventListener(ProgressEvent.SOCKET_DATA, onData);
            socket.connect("localhost", 8001);
        }

        private function write(message:String, end:Boolean = true):void {
            trace("write: " + message);
            socket.writeUTFBytes(message);
            if (end) {
                socket.writeByte(0);
            }
        }

        private function onConnect(event:Event):void {
            write("connect listener 1, ", false);
        }

        private function onConnectSecond(event:Event):void {
            write("connect listener 2");
            addEventListener(Event.ENTER_FRAME, onFrame);
        }

        private function onData(event:ProgressEvent):void {
            var message:String = socket.readUTFBytes(socket.bytesAvailable);
            received[frame] += message;
            if (message.indexOf("connect") != -1) {
                write("data listener");
            }
        }

        private function onFrame(event:Event):void {
            // Leave a whole frame for the answers to the first two messages.
            if (++framesSinceConnect < 3) {
                return;
            }
            frame++;
            if (frame < 3) {
                write("frame " + frame);
                setTimeout(write, 150, "frame " + frame + ", timer");
            } else {
                removeEventListener(Event.ENTER_FRAME, onFrame);
                socket.close();
                for (var i:int = 0; i < received.length; i++) {
                    trace("received in frame " + i + ": " + received[i]);
                }
            }
        }
    }
}
