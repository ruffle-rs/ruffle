package {
    import flash.display.Sprite;

    public class Test extends Sprite {
        public function Test() {
            testSplit();
            testLimit();
            testNonAscii();
            testLastIndex();

            trace("Done");
        }

        private function testSplit():void {
            var regExps:Array = [
                /^/, /$/, /^/m, /$/m, /\b/, /(?=b)/, /(?=(b))/, /b*/, /x*/, /(?:)/,
                /x|$/, /(x)|$/, /x|(?=b)/, /(x*)/, /()x/, /(?<=a)/
            ];
            var texts:Array = ["", "a", "ab", "abb", "xab", "abx", "xabx", "ab\nab"];

            for each (var regExp:RegExp in regExps) {
                trace(regExp);

                for each (var text:String in texts) {
                    trace("  " + quote(text) + ": " + format(text.split(regExp)));
                }
            }
        }

        private function testLimit():void {
            for each (var regExp:RegExp in [/(?=b)/, /x|$/, /(x)|$/, /(x)|(?=b)/]) {
                for each (var limit:int in [1, 2, 3, 4]) {
                    trace(regExp + " with limit " + limit);

                    for each (var text:String in ["ab", "axb", "axaxb"]) {
                        trace("  " + quote(text) + ": " + format(text.split(regExp, limit)));
                    }
                }
            }
        }

        private function testNonAscii():void {
            var texts:Array = [
                "\u010D", "x\u010D", "\u010Dx\u010Db",
                "\uD83D\uDE00", "\uD83D\uDE00\u010D", "\uD83D\uDE00x\uD83D\uDE00b"
            ];

            for each (var regExp:RegExp in [/$/, /x|$/, /(x)|(?=b)/, /(?=\u010D)/]) {
                trace(regExp + " with non-ASCII text");

                for each (var text:String in texts) {
                    trace("  " + quote(text) + ": " + format(text.split(regExp)));
                }
            }
        }

        private function testLastIndex():void {
            for each (var regExp:RegExp in [/$/g, /x|$/g, /(?=b)/g]) {
                for each (var lastIndex:int in [0, 2, 100]) {
                    regExp.lastIndex = lastIndex;
                    trace(regExp + " with lastIndex " + lastIndex);
                    trace("  " + format("axaxb".split(regExp)));
                    trace("  lastIndex after: " + regExp.lastIndex);
                }
            }
        }

        private function format(parts:Array):String {
            return parts.map(quoteItem).join(", ");
        }

        private function quote(text:String):String {
            return "\"" + escape(text) + "\"";
        }

        private function quoteItem(item:String, index:int, array:Array):String {
            return quote(item);
        }
    }
}
