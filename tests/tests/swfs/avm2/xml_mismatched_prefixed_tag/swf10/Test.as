package {
    import flash.display.Sprite;

    // Tests parsing of XML in which prefixes or local names of the start tag
    // and the end tag may not match.
    public class Test extends Sprite {
        // Prefixes "a" and "b" are bound to the same namespace, "c" is bound
        // to another one, and "d" isn't bound at all.
        private static const START:String = "<root xmlns:a='same' xmlns:b='same' xmlns:c='other'>";
        private static const END:String = "</root>";

        private static const NAMES:Array = [
            "x", "a:x", "b:x", "c:x", "d:x", "a:y", "A:x", "a:X", ":x", "a:", "a", "a:a:x"
        ];

        public function Test() {
            for each (var start:String in ["x", "a:x"]) {
                for each (var end:String in NAMES) {
                    parse("<" + start + ">text</" + end + ">");
                }
            }

            trace("// nested tags");
            parse("<a:x><b:x></a:x></b:x>");
            parse("<a:x><b:y></a:x></b:y>");
            parse("<a:x><x></a:x></x>");
            parse("<x><a:x></x></x>");

            trace("// redeclared prefixes");
            parse("<a:x xmlns:a='new'></a:x>");
            parse("<a:x xmlns:a='new'></b:x>");
            parse("<x xmlns='same'></a:x>");
            parse("<a:x xmlns='same'></x>");
            parse("<x xmlns='new'></x>");
            parse("<x xmlns='new'></a:x>");
            parse("<x xmlns='new'></y>");

            trace("// other characters in the end tag");
            parse("<a:x></b:x >");
            parse("<a:x></b:x/>");
            parse("<a:x></b:x y='z'>");
            trace("// Done");
        }

        private function parse(source:String):void {
            try {
                trace(source + " -> " + new XML(START + source + END).toXMLString().replace(/\n */g, ""));
            } catch (e:Error) {
                trace(source + " -> " + Object(e).constructor);
                trace(e.getStackTrace());
            }
        }
    }
}
