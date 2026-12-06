package flash.net {
    import __ruffle__.stub_getter;
    import __ruffle__.stub_method;

    import flash.security.X509Certificate;
    import flash.utils.ByteArray;

    [API("674")]
    [Ruffle(InstanceAllocator)]
    public class SecureSocket extends Socket {
        public function SecureSocket() {
            super();
        }

        private static native function isSupportedInternal():Boolean;

        public static function get isSupported():Boolean {
            return isSupportedInternal();
        }

        public native function get serverCertificateStatus():String;

        [API("678")]
        public function get serverCertificate():X509Certificate {
            stub_getter("flash.net.SecureSocket", "serverCertificate");
            return null;
        }

        [API("678")]
        public function addBinaryChainBuildingCertificate(certificate:ByteArray, trusted:Boolean):void {
            stub_method("flash.net.SecureSocket", "addBinaryChainBuildingCertificate");
        }
    }
}
