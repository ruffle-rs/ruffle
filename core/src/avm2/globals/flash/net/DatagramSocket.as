package flash.net {
    import flash.errors.IOError;
    import flash.errors.IllegalOperationError;
    import flash.events.EventDispatcher;
    import flash.utils.ByteArray;

    // NOTE: Which error is thrown in which state matches the AIR 29 runtime.
    [API("668")] // AIR 2.0
    [Ruffle(InstanceAllocator)]
    public class DatagramSocket extends EventDispatcher {
        private var _bound:Boolean = false;
        private var _localAddress:String = null;
        private var _remoteAddress:String = null;
        private var _remotePort:int = 0;
        private var _closed:Boolean = false;

        public function DatagramSocket() {
        }

        private static native function isSupportedInternal():Boolean;
        private static native function isAddress(text:String):Boolean;
        // Returns the local address used to reach `remote`.
        private static native function routeAddress(remote:String):String;
        private native function bindInternal(localPort:int, localAddress:String):Boolean;
        private native function receiveInternal():void;
        private native function sendInternal(bytes:ByteArray, offset:uint, length:uint, address:String, port:int):void;
        private native function closeInternal():void;
        private native function localPortInternal():int;

        public static function get isSupported():Boolean {
            return isSupportedInternal();
        }

        public function get bound():Boolean {
            return this._bound;
        }

        public function get connected():Boolean {
            return this._remoteAddress != null;
        }

        public function get localAddress():String {
            return this._localAddress;
        }

        public function get localPort():int {
            return this._bound ? this.localPortInternal() : 0;
        }

        public function get remoteAddress():String {
            if (!this.bound) {
                return null;
            }
            return this._remoteAddress == null ? "" : this._remoteAddress;
        }

        public function get remotePort():int {
            return this._remotePort;
        }

        private static function invalidSocket():Error {
            return new IOError("Error #2002: Operation attempted on invalid socket.", 2002);
        }

        private static function checkPort(port:int, lowest:int):void {
            if (port < lowest || port > 65535) {
                throw new RangeError("Error #2003: Invalid socket port number specified.", 2003);
            }
        }

        private static function checkAddress(address:String):void {
            if (address == null || !isAddress(address)) {
                throw new ArgumentError("Error #2004: One of the parameters is invalid.", 2004);
            }
        }

        public function bind(localPort:int = 0, localAddress:String = "0.0.0.0"):void {
            if (this._closed || this.bound) {
                throw invalidSocket();
            }
            checkPort(localPort, 0);
            if (localAddress == null) {
                localAddress = "0.0.0.0";
            }
            checkAddress(localAddress);
            if (!this.bindInternal(localPort, localAddress)) {
                // The port is in use, or the address is not a local one.
                throw invalidSocket();
            }
            this._bound = true;
            this._localAddress = localAddress;
        }

        public function connect(remoteAddress:String, remotePort:int):void {
            if (this._closed) {
                throw invalidSocket();
            }
            checkAddress(remoteAddress);
            checkPort(remotePort, 1);
            if (!this.bound) {
                // Bind to the local address that routes to the remote host.
                var route:String = routeAddress(remoteAddress);
                this.bind(0, route == null ? "0.0.0.0" : route);
            }
            this._remoteAddress = remoteAddress;
            this._remotePort = remotePort;
        }

        public function receive():void {
            if (this._closed) {
                throw invalidSocket();
            }
            if (!this.bound) {
                this.bind();
            }
            this.receiveInternal();
        }

        public function send(bytes:ByteArray, offset:uint = 0, length:uint = 0, address:String = null, port:int = 0):void {
            if (this._closed) {
                throw invalidSocket();
            }
            if (bytes == null) {
                throw new TypeError("Error #2007: Parameter bytes must be non-null.", 2007);
            }
            if (this.connected) {
                if (address != null) {
                    throw new IllegalOperationError("Error #3225: Cannot send data to a location when connected.", 3225);
                }
                address = this._remoteAddress;
                port = this._remotePort;
            } else {
                checkAddress(address);
                checkPort(port, 1);
            }
            if (offset <= bytes.length && length > bytes.length - offset) {
                throw new RangeError("Error #2006: The supplied index is out of bounds.", 2006);
            }
            if (!this.bound) {
                this.bind();
            }
            if (offset < bytes.length) {
                this.sendInternal(bytes, offset, length, address, port);
            }
        }

        public function close():void {
            if (this._closed || !this.bound) {
                throw invalidSocket();
            }
            this.closeInternal();
            this._bound = false;
            this._localAddress = null;
            this._remoteAddress = null;
            this._remotePort = 0;
            this._closed = true;
        }
    }
}
