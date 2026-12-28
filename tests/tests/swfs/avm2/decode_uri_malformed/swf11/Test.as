package {
    import flash.display.Sprite;

    // Tests decodeURI and decodeURIComponent with escape sequences covering
    // the whole range of encoded bytes, including those which are truncated or
    // aren't valid UTF-8.
    //
    // Decoded strings are traced as character codes, as they may contain
    // characters which can't be traced. Results of calls with consecutive
    // arguments are merged when they are the same.
    public class Test extends Sprite {
        private static const FUNCTIONS:Object = {
            "decodeURI": decodeURI,
            "decodeURIComponent": decodeURIComponent
        };

        public function Test() {
            for each (var name:String in ["decodeURI", "decodeURIComponent"]) {
                testSingleBytes(name);
                testTruncated(name);
                testErrors(name);
            }
            // The functions differ in handling of single bytes only, so it's
            // enough to test sequences of bytes with one of them.
            testSequences("decodeURI");
            trace("// Done");
        }

        private function testSingleBytes(name:String):void {
            trace("// " + name + ", a single byte");
            for (var byte:int = 0; byte <= 0xFF; byte++) {
                trace(escaped([byte]) + " -> " + decode(name, escaped([byte])));
            }
        }

        private function testTruncated(name:String):void {
            trace("// " + name + ", truncated and malformed escapes");
            var sources:Array = [
                "%", "%4", "%%", "%41%", "a%", "%4%41", "%G1", "%1G", "% 41", "%+41", "%-1", "%0x41",
                "%4a", "%4A", "%6a%6A", "%2f", "%2F", "%3a%3A", "%u0041", "%2541", "%\u0661\u0661",
                "%C3", "%C3%", "%C3%A", "%C3a", "%C3%G9", "%C3\u00A9", "%c3%a9", "%C3%A9", "%C3%A9%",
                "%E2%82", "%E2%82%", "%E2%82a", "%E2a%82%AC", "%E2%82%AC", "%F0%9F%98", "%F0%9F%98%AD",
                "\u00E9", "\u20AC%41", "\uD83D\uDE2D"
            ];
            // Unpaired surrogates can't be written as literals.
            var high:String = String["fromCharCode"](0xD83D);
            var low:String = String["fromCharCode"](0xDE2D);
            sources.push(high, low, high + "%41", "a" + low, low + high);
            for each (var source:String in sources) {
                trace(codes(source) + " -> " + decode(name, source));
            }
        }

        // Sequences of two, three and four bytes. Each byte is changed
        // separately, while the other ones stay the same. Not every value of
        // bytes other than the first one is tested, ranges in the output are
        // the ones between the tested values.
        private function testSequences(name:String):void {
            var byte:int;

            trace("// " + name + ", first byte");
            for each (var tail:Array in [[0x80], [0x80, 0x80], [0x90, 0x80, 0x80], [0xBF, 0xBF, 0xBF], [0x80, 0x80, 0x80, 0x80]]) {
                var merger:Merger = new Merger();
                for (byte = 0x80; byte <= 0xFF; byte++) {
                    merger.add(escaped([byte].concat(tail)), decode(name, escaped([byte].concat(tail))));
                }
                merger.finish();
            }

            trace("// " + name + ", second byte");
            for each (var first:int in [0xC0, 0xC1, 0xC2, 0xDF, 0xE0, 0xE1, 0xED, 0xEF, 0xF0, 0xF1, 0xF4, 0xF5, 0xF7]) {
                merger = new Merger();
                var rest:Array = first < 0xE0 ? [] : first < 0xF0 ? [0x80] : [0x80, 0x80];
                for (byte = 0; byte <= 0xFF; byte += (byte >= 0x7E && byte <= 0xC1) ? 1 : 0x0E) {
                    var bytes:Array = [first, byte].concat(rest);
                    merger.add(escaped(bytes), decode(name, escaped(bytes)));
                }
                merger.finish();
            }

            trace("// " + name + ", third byte of four");
            for each (var ends:Array in [[0xF0, 0x9F, 0x80], [0xF4, 0x8F, 0xBF]]) {
                merger = new Merger();
                for each (byte in [0x00, 0x41, 0x7F, 0x80, 0x81, 0x98, 0xBE, 0xBF, 0xC0, 0xFF]) {
                    bytes = [ends[0], ends[1], byte, ends[2]];
                    merger.add(escaped(bytes), decode(name, escaped(bytes)));
                }
                merger.finish();
            }

            trace("// " + name + ", last byte");
            for each (var head:Array in [[0xE2, 0x82], [0xEF, 0xBF], [0xF0, 0x9F, 0x98], [0xF4, 0x8F, 0xBF]]) {
                for each (byte in [0x00, 0x41, 0x7F, 0x80, 0xBD, 0xBE, 0xBF, 0xC0, 0xFF]) {
                    trace(escaped(head.concat(byte)) + " -> " + decode(name, escaped(head.concat(byte))));
                }
            }

            trace("// " + name + ", encoded surrogates");
            for each (var source:String in ["%ED%9F%BF", "%ED%A0%80", "%ED%AF%BF", "%ED%B0%80", "%ED%BF%BF", "%EE%80%80", "%ED%A0%BD%ED%B8%AD"]) {
                trace(source + " -> " + decode(name, source));
            }
        }

        private function testErrors(name:String):void {
            trace("// " + name + ", errors");
            for each (var source:String in ["%", "%GG", "%80", "%C3%41", "%F8%80%80%80%80", "%C0%80"]) {
                try {
                    trace(source + " -> " + codes(FUNCTIONS[name](source)));
                } catch (e:Error) {
                    trace(source + " -> " + Object(e).constructor);
                    trace(e.getStackTrace());
                }
            }
        }

        // Errors are traced fully only by testErrors to keep the output short.
        private static function decode(name:String, source:String):String {
            try {
                return codes(FUNCTIONS[name](source));
            } catch (e:Error) {
                return Object(e).constructor + " #" + e.errorID;
            }
            return null;
        }

        private static function escaped(bytes:Array):String {
            var result:String = "";
            for each (var byte:int in bytes) {
                result += "%" + (byte < 0x10 ? "0" : "") + byte.toString(16).toUpperCase();
            }
            return result;
        }

        // Printable characters are kept, other ones are replaced by codes.
        private static function codes(value:String):String {
            var result:String = "";
            for (var i:int = 0; i < value.length; i++) {
                var code:int = value.charCodeAt(i);
                result += code < 0x20 || code > 0x7E ? "{" + code.toString(16) + "}" : value.charAt(i);
            }
            return "\"" + result + "\"";
        }
    }
}

// Merges consecutive cases which have the same result, e.g. an error.
class Merger {
    private var first:String;
    private var last:String;
    private var result:String;

    public function add(source:String, result:String):void {
        if (result != this.result) {
            finish();
            this.first = source;
            this.result = result;
        }
        this.last = source;
    }

    public function finish():void {
        if (this.first != null) {
            trace(this.first + (this.first == this.last ? "" : " to " + this.last) + " -> " + this.result);
        }
        this.first = null;
        this.result = null;
    }
}
