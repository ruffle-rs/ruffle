package flash.events {
    import flash.net.Socket;

    [API("668")] // AIR 2.0
    public class ServerSocketConnectEvent extends Event {
        public static const CONNECT:String = "connect";

        private var _socket:Socket;

        public function ServerSocketConnectEvent(type:String, bubbles:Boolean = false, cancelable:Boolean = false, socket:Socket = null) {
            super(type, bubbles, cancelable);
            this._socket = socket;
        }

        public function get socket():Socket {
            return this._socket;
        }
        public function set socket(value:Socket):void {
            this._socket = value;
        }

        override public function clone():Event {
            return new ServerSocketConnectEvent(this.type, this.bubbles, this.cancelable, this.socket);
        }

        override public function toString():String {
            return this.formatToString("ServerSocketConnectEvent", "type", "bubbles", "cancelable", "socket");
        }
    }
}
