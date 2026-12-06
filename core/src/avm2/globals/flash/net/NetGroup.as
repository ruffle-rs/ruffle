package flash.net {
    import __ruffle__.stub_getter;
    import __ruffle__.stub_method;

    import flash.events.EventDispatcher;
    import flash.events.NetStatusEvent;

    // NOTE: Only joining a group, neighbor events and sendToAllNeighbors() are
    // implemented. Posting, object replication and directed routing are stubs.
    [API("667")]
    [Ruffle(InstanceAllocator)]
    public class NetGroup extends EventDispatcher {
        private var _connection:NetConnection;
        private var _closed:Boolean = false;

        public function NetGroup(connection:NetConnection, groupspec:String) {
            if (connection == null) {
                throw new TypeError("Error #2007: Parameter connection must be non-null.", 2007);
            }
            this._connection = connection;
            this.join(connection, groupspec);
        }

        private native function join(connection:NetConnection, groupspec:String):void;
        private native function leave():void;
        private native function neighborCountInternal():Number;
        private native function sendToAllNeighborsInternal(message:Object):String;

        // Properties and methods throw once the connection is closed.
        private function checkConnection():void {
            if (!this._connection.connected) {
                throw new ArgumentError("Error #2126: NetConnection object must be connected.", 2126);
            }
        }

        public function close():void {
            if (!this._connection.connected) {
                return;
            }
            this.leave();
            this._closed = true;
            // NOTE: AIR dispatches this synchronously, on every call.
            this._connection.dispatchEvent(new NetStatusEvent(NetStatusEvent.NET_STATUS, false, false, {
                            code: "NetGroup.Connect.Closed",
                            level: "status",
                            group: this
                        }));
        }

        public function get neighborCount():Number {
            this.checkConnection();
            return this._closed ? 0 : this.neighborCountInternal();
        }

        public function get estimatedMemberCount():Number {
            this.checkConnection();
            stub_getter("flash.net.NetGroup", "estimatedMemberCount");
            // This is only exact while every member is a neighbor.
            return this._closed ? 0 : this.neighborCountInternal() + 1;
        }

        public function sendToAllNeighbors(message:Object):String {
            this.checkConnection();
            return this._closed ? "" : this.sendToAllNeighborsInternal(message);
        }

        public function sendToNeighbor(message:Object, sendMode:String):String {
            stub_method("flash.net.NetGroup", "sendToNeighbor");
            return "no route";
        }

        public function sendToNearest(message:Object, groupAddress:String):String {
            stub_method("flash.net.NetGroup", "sendToNearest");
            return "no route";
        }

        public function post(message:Object):String {
            stub_method("flash.net.NetGroup", "post");
            return null;
        }

        public function addNeighbor(peerID:String):Boolean {
            stub_method("flash.net.NetGroup", "addNeighbor");
            return false;
        }

        public function addMemberHint(peerID:String):Boolean {
            stub_method("flash.net.NetGroup", "addMemberHint");
            return false;
        }

        public native function convertPeerIDToGroupAddress(peerID:String):String;

        // The range of group addresses this member is responsible for.
        // TODO: This is only right for a group with no other member, where both
        // ends are the member's own address. The range shrinks as neighbors connect.
        public function get localCoverageFrom():String {
            this.checkConnection();
            stub_getter("flash.net.NetGroup", "localCoverageFrom");
            return this._closed ? "" : this.convertPeerIDToGroupAddress(this._connection.nearID);
        }

        public function get localCoverageTo():String {
            this.checkConnection();
            stub_getter("flash.net.NetGroup", "localCoverageTo");
            return this._closed ? "" : this.convertPeerIDToGroupAddress(this._connection.nearID);
        }

        public function get receiveMode():String {
            this.checkConnection();
            return this._closed ? "" : "exact";
        }

        public function get replicationStrategy():String {
            this.checkConnection();
            return this._closed ? "error" : "lowestFirst";
        }

        public function addHaveObjects(startIndex:Number, endIndex:Number):void {
            stub_method("flash.net.NetGroup", "addHaveObjects");
        }

        public function removeHaveObjects(startIndex:Number, endIndex:Number):void {
            stub_method("flash.net.NetGroup", "removeHaveObjects");
        }

        public function addWantObjects(startIndex:Number, endIndex:Number):void {
            stub_method("flash.net.NetGroup", "addWantObjects");
        }

        public function removeWantObjects(startIndex:Number, endIndex:Number):void {
            stub_method("flash.net.NetGroup", "removeWantObjects");
        }

        public function writeRequestedObject(requestID:int, object:Object):void {
            stub_method("flash.net.NetGroup", "writeRequestedObject");
        }

        public function denyRequestedObject(requestID:int):void {
            stub_method("flash.net.NetGroup", "denyRequestedObject");
        }
    }
}
