package flash.net {
    import flash.errors.IOError;
    import flash.events.EventDispatcher;

    // NOTE: Which error is thrown in which state matches the AIR 29 runtime.
    [API("668")] // AIR 2.0
    public class ServerSocket extends EventDispatcher {
        // The id of the native socket, or -1 if this socket is not bound.
        private var _id:int = -1;
        private var _localAddress:String = null;
        private var _listening:Boolean = false;
        private var _closed:Boolean = false;

        public function ServerSocket() {
        }

        private static native function isAddress(text:String):Boolean;
        private native function bindInternal(localPort:int, localAddress:String):int;
        private native function listenInternal(id:int, backlog:int):void;
        private native function closeInternal(id:int):void;
        private native function boundPort(id:int):int;

        public static function get isSupported():Boolean {
            return true;
        }

        public function get bound():Boolean {
            return this._id != -1;
        }

        public function get listening():Boolean {
            return this._listening;
        }

        public function get localAddress():String {
            return this._localAddress;
        }

        public function get localPort():int {
            return this.bound ? this.boundPort(this._id) : 0;
        }

        private static function invalidSocket():Error {
            return new IOError("Error #2002: Operation attempted on invalid socket.", 2002);
        }

        public function bind(localPort:int = 0, localAddress:String = "0.0.0.0"):void {
            if (this._closed || this.bound) {
                throw invalidSocket();
            }
            if (localPort < 0 || localPort > 65535) {
                throw new RangeError("Error #2003: Invalid socket port number specified.", 2003);
            }
            if (localAddress == null) {
                localAddress = "0.0.0.0";
            }
            if (!isAddress(localAddress)) {
                throw new ArgumentError("Error #2004: One of the parameters is invalid.", 2004);
            }
            var id:int = this.bindInternal(localPort, localAddress);
            if (id == -1) {
                // The port is in use, or the address is not a local one.
                throw invalidSocket();
            }
            this._id = id;
            this._localAddress = localAddress;
        }

        public function listen(backlog:int = 0):void {
            if (this._closed || !this.bound) {
                throw invalidSocket();
            }
            if (backlog < 0) {
                throw new RangeError("Error #2006: The supplied index is out of bounds.", 2006);
            }
            if (!this._listening) {
                this.listenInternal(this._id, backlog);
                this._listening = true;
            }
        }

        public function close():void {
            if (this._closed || !this.bound) {
                throw invalidSocket();
            }
            this.closeInternal(this._id);
            this._id = -1;
            this._localAddress = null;
            this._listening = false;
            this._closed = true;
        }
    }
}
