package flash.net {
    import flash.crypto.generateRandomBytes;
    import flash.utils.ByteArray;

    // A group specifier is "G:" followed by a list of options in hexadecimal.
    // Each option is a length, a type and a value. The options before the
    // zero-length option identify the group, the ones after it only help
    // with joining it.
    [API("667")]
    public class GroupSpecifier {
        private var _name:String;
        private var _routingEnabled:Boolean = false;
        private var _multicastEnabled:Boolean = false;
        private var _objectReplicationEnabled:Boolean = false;
        private var _postingEnabled:Boolean = false;
        private var _serverChannelEnabled:Boolean = false;
        private var _peerToPeerDisabled:Boolean = false;
        private var _ipMulticastMemberUpdatesEnabled:Boolean = false;
        private var _minGroupspecVersion:int = 2;
        private var _publishPassword:String = null;
        private var _publishSalt:String = null;
        private var _postingPassword:String = null;
        private var _postingSalt:String = null;
        // 32 random bytes in hexadecimal, set by makeUnique().
        private var _unique:String = null;
        private var _addresses:String = "";
        private var _bootstrapPeers:String = "";

        public function GroupSpecifier(name:String) {
            if (name == null || name.length == 0) {
                throw new ArgumentError("Name can not be empty");
            }
            this._name = name;
        }

        private static native function sha256(data:ByteArray):String;

        private static function hexByte(value:int):String {
            var text:String = (value & 0xff).toString(16);
            return text.length < 2 ? "0" + text : text;
        }

        // A variable-length integer: 7 bits per byte, with the high bit set on
        // every byte except the last.
        private static function hexLength(value:uint):String {
            var text:String = hexByte(value & 0x7f);
            value >>>= 7;
            while (value != 0) {
                text = hexByte((value & 0x7f) | 0x80) + text;
                value >>>= 7;
            }
            return text;
        }

        private static function hexBytes(bytes:ByteArray):String {
            var text:String = "";
            for (var i:uint = 0; i < bytes.length; i++) {
                text += hexByte(bytes[i]);
            }
            return text;
        }

        private static function hexText(value:String):String {
            var bytes:ByteArray = new ByteArray();
            bytes.writeUTFBytes(value);
            return hexBytes(bytes);
        }

        private static function option(type:int, hexValue:String):String {
            return hexLength(hexValue.length / 2 + 1) + hexByte(type) + hexValue;
        }

        // A password is stored as its salt followed by the SHA-256 hash of the
        // salt and the password.
        private static function passwordOption(type:int, password:String, salt:String):String {
            var salted:ByteArray = new ByteArray();
            var saltHex:String = "";
            if (salt != null) {
                salted.writeUTFBytes(salt);
                saltHex = hexBytes(salted);
            }
            salted.writeUTFBytes(password);
            return option(type, saltHex + sha256(salted));
        }

        private static function parseIPv4(text:String):String {
            var parts:Array = text.split(".");
            if (parts.length != 4) {
                return null;
            }
            var hex:String = "";
            for each (var part:String in parts) {
                if (!(/^[0-9]+$/.test(part))) {
                    return null;
                }
                if (Number(part) > 255) {
                    throw new RangeError();
                }
                hex += hexByte(int(part));
            }
            return hex;
        }

        private static function parseIPv6(text:String):String {
            // An IPv4 address at the end fills the last two groups.
            var lastColon:int = text.lastIndexOf(":");
            if (text.indexOf(".", lastColon) != -1) {
                var ipv4:String = parseIPv4(text.substr(lastColon + 1));
                if (ipv4 == null) {
                    return null;
                }
                text = text.substr(0, lastColon + 1) + ipv4.substr(0, 4) + ":" + ipv4.substr(4);
            }
            var halves:Array = text.split("::");
            if (halves.length > 2) {
                return null;
            }
            var head:Array = halves[0].length > 0 ? halves[0].split(":") : [];
            var tail:Array = halves.length == 2 && halves[1].length > 0 ? halves[1].split(":") : [];
            var missing:int = 8 - head.length - tail.length;
            if (halves.length == 1 ? missing != 0 : missing < 1) {
                return null;
            }
            var groups:Array = head;
            for (var i:int = 0; i < missing; i++) {
                groups.push("0");
            }
            groups = groups.concat(tail);
            var hex:String = "";
            for each (var group:String in groups) {
                if (!(/^[0-9a-fA-F]{1,4}$/.test(group))) {
                    return null;
                }
                hex += ("0000" + group.toLowerCase()).substr(-4);
            }
            return hex;
        }

        // NOTE: Flash Player also accepts some malformed addresses that this
        // rejects, such as "1.2.3.4.5", "1.2.3.4a", "g::1", or an IPv6
        // address with a zone ID ("fe80::1%en0"), and encodes them in ways
        // that aren't consistent enough to match.
        private static function parseIP(text:String):String {
            if (text == null) {
                return null;
            }
            text = text.replace(/^\s+|\s+$/g, "");
            if (text.charAt(0) == "[" && text.charAt(text.length - 1) == "]") {
                text = text.substr(1, text.length - 2);
            }
            return text.indexOf(":") != -1 ? parseIPv6(text) : parseIPv4(text);
        }

        public static function encodePostingAuthorization(password:String):String {
            if (password == null) {
                throw new TypeError("Error #2007: Parameter value must be non-null.", 2007);
            }
            return option(0x17, hexText(password));
        }

        public static function encodePublishAuthorization(password:String):String {
            if (password == null) {
                throw new TypeError("Error #2007: Parameter value must be non-null.", 2007);
            }
            return option(0x15, hexText(password));
        }

        public static function encodeIPMulticastAddressSpec(address:String, port:* = null, source:String = null):String {
            if (address == null) {
                throw new TypeError("Error #2007: Parameter value must be non-null.", 2007);
            }
            // If no port is given, it is the last part of the address.
            if (port == null) {
                var colon:int = address.lastIndexOf(":");
                if (colon == -1 || address.charAt(address.length - 1) == "]") {
                    throw new ArgumentError("Invalid address");
                }
                port = address.substr(colon + 1);
                address = address.substr(0, colon);
            }
            var addressHex:String = parseIP(address);
            if (addressHex == null) {
                throw new ArgumentError("Invalid address");
            }
            var portNumber:int = int(port);
            if (portNumber > 65535 || portNumber <= -256) {
                throw new RangeError();
            }
            var sourceHex:String = "";
            if (source != null) {
                sourceHex = parseIP(source);
                if (sourceHex == null) {
                    throw new ArgumentError("Invalid address");
                }
            }
            // NOTE: Flash Player keeps only the low byte of a negative port.
            var portHex:String = portNumber < 0 ? "00" + hexByte(portNumber) : hexByte(portNumber >> 8) + hexByte(portNumber);
            return option(0x0a, addressHex + portHex + sourceHex);
        }

        public static function encodeBootstrapPeerIDSpec(peerID:String):String {
            if (peerID == null) {
                throw new TypeError("Error #2007: Parameter value must be non-null.", 2007);
            }
            // NOTE: Flash Player doesn't validate the peer ID.
            return hexLength(peerID.length / 2 + 1) + "0b" + peerID;
        }

        public static function get maxSupportedGroupspecVersion():int {
            return 2;
        }

        public function get routingEnabled():Boolean {
            return this._routingEnabled;
        }
        public function set routingEnabled(value:Boolean):void {
            this._routingEnabled = value;
        }

        public function get multicastEnabled():Boolean {
            return this._multicastEnabled;
        }
        public function set multicastEnabled(value:Boolean):void {
            this._multicastEnabled = value;
        }

        public function get objectReplicationEnabled():Boolean {
            return this._objectReplicationEnabled;
        }
        public function set objectReplicationEnabled(value:Boolean):void {
            this._objectReplicationEnabled = value;
        }

        public function get postingEnabled():Boolean {
            return this._postingEnabled;
        }
        public function set postingEnabled(value:Boolean):void {
            this._postingEnabled = value;
        }

        public function get serverChannelEnabled():Boolean {
            return this._serverChannelEnabled;
        }
        public function set serverChannelEnabled(value:Boolean):void {
            this._serverChannelEnabled = value;
        }

        public function get peerToPeerDisabled():Boolean {
            return this._peerToPeerDisabled;
        }
        public function set peerToPeerDisabled(value:Boolean):void {
            this._peerToPeerDisabled = value;
        }

        public function get ipMulticastMemberUpdatesEnabled():Boolean {
            return this._ipMulticastMemberUpdatesEnabled;
        }
        public function set ipMulticastMemberUpdatesEnabled(value:Boolean):void {
            this._ipMulticastMemberUpdatesEnabled = value;
        }

        public function get minGroupspecVersion():int {
            return this._minGroupspecVersion;
        }
        public function set minGroupspecVersion(value:int):void {
            this._minGroupspecVersion = value;
        }

        public function makeUnique():void {
            this._unique = hexBytes(generateRandomBytes(32));
        }

        public function setPublishPassword(password:String = null, salt:String = null):void {
            this._publishPassword = (password == null || password.length == 0) ? null : password;
            this._publishSalt = salt;
        }

        public function setPostingPassword(password:String = null, salt:String = null):void {
            this._postingPassword = (password == null || password.length == 0) ? null : password;
            this._postingSalt = salt;
        }

        public function addIPMulticastAddress(address:String, port:* = null, source:String = null):void {
            this._addresses += encodeIPMulticastAddressSpec(address, port, source);
        }

        public function addBootstrapPeer(peerID:String):void {
            this._bootstrapPeers += encodeBootstrapPeerIDSpec(peerID);
        }

        public function authorizations():String {
            var text:String = "";
            if (this._publishPassword != null) {
                text += encodePublishAuthorization(this._publishPassword);
            }
            if (this._postingPassword != null) {
                text += encodePostingAuthorization(this._postingPassword);
            }
            return text;
        }

        public function groupspecWithoutAuthorizations():String {
            var text:String = "G:";
            if (this._minGroupspecVersion >= 2) {
                text += "027f" + hexByte(this._minGroupspecVersion);
            }
            if (this._routingEnabled) {
                text += "0100";
            }
            if (this._multicastEnabled) {
                text += "0101";
            }
            if (this._objectReplicationEnabled) {
                text += "0102";
            }
            if (this._postingEnabled) {
                text += "0103";
            }
            if (this._publishPassword != null) {
                text += passwordOption(0x05, this._publishPassword, this._publishSalt);
            }
            if (this._postingPassword != null) {
                text += passwordOption(0x07, this._postingPassword, this._postingSalt);
            }
            if (this._serverChannelEnabled) {
                text += "010c";
            }
            if (this._peerToPeerDisabled) {
                text += "010d";
            }
            text += option(0x0e, hexText(this._name));
            if (this._unique != null) {
                text += option(0x0e, this._unique);
            }
            if (this._ipMulticastMemberUpdatesEnabled) {
                text += "011b";
            }
            return text + "00" + this._addresses + this._bootstrapPeers;
        }

        public function groupspecWithAuthorizations():String {
            return this.groupspecWithoutAuthorizations() + this.authorizations();
        }

        public function toString():String {
            return this.groupspecWithAuthorizations();
        }
    }
}
