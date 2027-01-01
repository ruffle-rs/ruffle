package {
    import flash.display.Sprite;
    import flash.utils.ByteArray;

    // Tests ByteArray.writeMultiByte and ByteArray.readMultiByte with
    // different charsets, including characters which are missing from the
    // charset, and bytes which are invalid in it.
    public class Test extends Sprite {
        // Names of charsets with characters which can be represented in them
        private static const CHARSETS:Array = [
            ["utf-8", "\u00E9\u20AC\u0105\u0416\u3042\uAC00\uD83D\uDE00\uFEFFa"],
            ["UTF-8", "\u00E9"], ["us-ascii", "~\\"],
            ["iso-8859-1", "\u00E9\u00DF"], ["ISO-8859-1", "\u00E9\u00DF"], ["latin1", "\u00E9\u00DF"],
            ["iso-8859-2", "\u00E9\u0105"], ["iso-8859-5", "\u0416"], ["iso-8859-15", "\u00E9\u20AC"],
            ["windows-1250", "\u00E9\u0105\u20AC"], ["windows-1251", "\u0416\u20AC"],
            ["windows-1252", "\u00E9\u20AC"], ["shift-jis", "\u0416\u3042\u4E9C\uFF71"],
            ["shift_jis", "\u0416\u3042\u4E9C\uFF71"], ["euc-jp", "\u0416\u3042\u4E9C"],
            ["gb2312", "\u0416\u3042\u554A"], ["big5", "\u4E00"], ["koi8-r", "\u0416"], ["koi8-u", "\u0416"],
            ["ibm437", "\u00E9\u00DF"], ["macintosh", "\u00E9\u20AC"],
            ["utf-16", "\u00E9\u3042\uD83D\uDE00\uFEFFa"], ["utf-16le", "\u00E9\u3042\uD83D\uDE00\uFEFFa"],
            ["utf-16be", "\u00E9\u3042\uD83D\uDE00\uFEFFa"], ["UTF-16", "\u00E9"], ["unicode", "\u00E9\u3042"],
            ["unicodeFFFE", "\u00E9\u3042"]
        ];

        private static const BYTES:Array = [
            ["utf-8", [0xEF, 0xBB, 0xBF, 0x61]], ["shift-jis", [0xB1, 0x5C, 0x7E]],
            ["utf-16le", [0x61, 0x00, 0x62]], ["utf-16be", [0x00, 0x61, 0x62]],
            ["utf-16", [0x61, 0x00, 0x62, 0x00]], ["utf-16", [0xFF, 0xFE, 0x61, 0x00]],
            ["utf-16", [0xFE, 0xFF, 0x00, 0x61]], ["utf-16le", [0xFF, 0xFE, 0x61, 0x00]],
            ["utf-16be", [0xFE, 0xFF, 0x00, 0x61]], ["utf-16le", [0x3D, 0xD8, 0x61, 0x00]],
            ["utf-16le", [0x61, 0x00, 0x00, 0x00, 0x62, 0x00]], ["iso-8859-1", [0x61, 0x00, 0x62]]
        ];

        private static const SINGLE_BYTE_CHARSETS:Array = [
            "iso-8859-1", "iso-8859-2", "iso-8859-5", "iso-8859-15", "windows-1250", "windows-1251", "windows-1252",
            "koi8-r", "koi8-u", "ibm437", "macintosh"
        ];

        private static const MULTI_BYTE_CHARSETS:Array = [
            "utf-8", "us-ascii", "shift-jis", "euc-jp", "gb2312", "big5", "utf-16le", "utf-16be"
        ];

        private static const INVALID_BYTES:Array = [
            [0x80], [0xFF], [0x61, 0xFF, 0x62], [0x81, 0x20, 0x61], [0xC3, 0x28], [0xE2, 0x82], [0xED, 0xA0, 0x80],
            [0xC0, 0x80], [0xF0, 0x9F, 0x98, 0x80], [0x8F, 0xA1, 0xA1]
        ];

        public function Test() {
            var charset:*;
            var bytes:ByteArray;

            trace("// writing and reading back");
            for each (var item:Array in CHARSETS) {
                bytes = new ByteArray();
                bytes.writeMultiByte("aB1 " + item[1], item[0]);
                trace(item[0] + ": " + hex(bytes) + ", position " + bytes.position);
                bytes.position = 0;
                trace("  " + escape(bytes.readMultiByte(bytes.length, item[0])));
            }

            trace("// null characters");
            for each (charset in ["utf-8", "us-ascii", "shift-jis", "utf-16le"]) {
                for each (var text:String in ["", "a\u0000b", "\u0000"]) {
                    write(text, charset);
                }
            }

            trace("// characters missing from most charsets");
            for each (charset in MULTI_BYTE_CHARSETS.concat(SINGLE_BYTE_CHARSETS)) {
                for each (text in ["\u0105", "\u4E00", "\u2192", "\uFFFD", "a\u0105b"]) {
                    write(text, charset);
                }
            }

            trace("// unpaired surrogates");
            // The compiler replaces unpaired surrogates in literals.
            var high:String = String["fromCharCode"](0xD83D);
            var low:String = String["fromCharCode"](0xDE00);
            for each (charset in MULTI_BYTE_CHARSETS.concat("windows-1252")) {
                for each (text in [high, low + "a", "a" + high + "b", low + high]) {
                    write(text, charset);
                }
            }

            trace("// reading");
            for each (item in BYTES) {
                read(item[1], item[0]);
            }

            trace("// reading invalid bytes");
            for each (charset in MULTI_BYTE_CHARSETS) {
                for each (var invalid:Array in INVALID_BYTES) {
                    read(invalid, charset);
                }
            }

            trace("// reading bytes from 80 to FF");
            for each (charset in SINGLE_BYTE_CHARSETS) {
                bytes = new ByteArray();
                for (var i:int = 0x80; i <= 0xFF; i++) {
                    bytes.writeByte(i);
                }
                bytes.position = 0;
                trace(charset + ": " + escape(bytes.readMultiByte(bytes.length, charset)));
            }

            trace("// arguments");
            for each (charset in [null, undefined]) {
                run("write, " + charset, function():void {
                    new ByteArray().writeMultiByte("a", charset);
                });
                run("read, " + charset, function():void {
                    new ByteArray().readMultiByte(1, charset);
                });
            }
            run("write null", function():void {
                new ByteArray().writeMultiByte(null, "utf-8");
            });
            run("write null, null", function():void {
                new ByteArray().writeMultiByte(null, null);
            });
            for each (var length:* in [0, 1, 2, 5, 6, -1, uint.MAX_VALUE]) {
                run("read " + length, function():void {
                    var source:ByteArray = new ByteArray();
                    source.writeMultiByte("abcde", "utf-8");
                    source.position = 0;
                    try {
                        trace("  " + escape(source.readMultiByte(length, "utf-8")));
                    } finally {
                        trace("  position " + source.position);
                    }
                });
            }
        }

        private function write(text:String, charset:String):void {
            var bytes:ByteArray = new ByteArray();
            bytes.writeMultiByte(text, charset);
            trace(charset + ", " + codes(text) + ": " + hex(bytes));
        }

        private function read(values:Array, charset:String):void {
            var bytes:ByteArray = new ByteArray();
            for each (var value:int in values) {
                bytes.writeByte(value);
            }
            bytes.position = 0;
            trace(charset + ", " + hex(bytes) + ": " + escape(bytes.readMultiByte(bytes.length, charset)) + ", position " + bytes.position);
        }

        private function run(name:String, callback:Function):void {
            trace(name);
            try {
                callback();
            } catch (e:Error) {
                trace("  " + Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
        }

        private function hex(bytes:ByteArray):String {
            var result:Array = [];
            for (var i:int = 0; i < bytes.length; i++) {
                result.push((bytes[i] < 16 ? "0" : "") + bytes[i].toString(16));
            }
            return "[" + result.join(" ") + "]";
        }

        private function codes(text:String):String {
            var result:Array = [];
            for (var i:int = 0; i < text.length; i++) {
                result.push(text.charCodeAt(i).toString(16));
            }
            return "\"" + result.join(" ") + "\"";
        }
    }
}
