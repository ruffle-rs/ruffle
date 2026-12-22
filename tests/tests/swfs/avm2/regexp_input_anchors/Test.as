package {
    import flash.display.Sprite;

    public class Test extends Sprite {
        public function Test() {
            testAnchors();
            testReplaceAndSplit();
            testLastIndex();
            testEmail();

            trace("Done");
        }

        private function testAnchors():void {
            var patterns:Array = [
                "\\Aab", "ab\\z", "\\Aab\\z", "\\A", "\\z", "(c|\\A)ab", "ab(c|\\z)",
                "\\A*ab", "ab\\z?", "ab\\z{2}"
            ];
            var texts:Array = ["ab", "cab", "abc", "Aab", "abz", "\nab", "ab\n", "ab\nab", ""];

            for each (var flags:String in ["", "m"]) {
                for each (var pattern:String in patterns) {
                    trace("/" + pattern + "/" + flags);

                    for each (var text:String in texts) {
                        var match:Object = new RegExp(pattern, flags).exec(text);
                        var result:String = match ? "index " + match.index + ", length " + match[0].length : "no match";

                        trace("  \"" + text.replace("\n", "\\n") + "\": " + result);
                    }
                }
            }
        }

        private function testReplaceAndSplit():void {
            trace("Replace \\A: " + "abab".replace(/\Aab/g, "-"));
            trace("Replace \\z: " + "abab".replace(/ab\z/g, "-"));

            trace("Split at ab\\z: " + "abab".split(/ab\z/).length);
        }

        private function testLastIndex():void {
            var regExp:RegExp = /\Aab/g;

            for each (var lastIndex:int in [0, 2]) {
                regExp.lastIndex = lastIndex;
                trace("\\A with lastIndex " + lastIndex + ": " + regExp.exec("abab"));
            }
        }

        private function testEmail():void {
            var email:RegExp = /^(\w|[_.\-])+@((\w|-)+\.)+\w{2,4}\z/;

            trace("user@example.com: " + email.test("user@example.com"));
            trace("user@example.com\\n: " + email.test("user@example.com\n"));
            trace("user@example: " + email.test("user@example"));
        }
    }
}
