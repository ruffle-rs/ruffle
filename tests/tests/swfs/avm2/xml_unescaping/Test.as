package {
    import flash.display.Sprite;

    public class Test extends Sprite {
        private const CASES:Array = [
            "A &amp; &#39; B",
            "&amp;&lt;&gt;&quot;&apos;",
            "é&amp;ř&",
            "A & &thing; B",
            "A &&thing; B",
            "A &&&thing; B",
            "A &&amp; B",
            "A &amp;&amp; B",
            "& &amp;",
            "&&&amp;&",
            "a & b",
            "&unknown;",
            "&;",
            "&amp",
            "&amp;;",
            "a;&lt;b&",
            "x&&y=z,&a;b&"
        ];

        public function Test() {
            for each (var input:String in CASES) {
                var text:XML = new XML("<data>" + input + "</data>");
                var attribute:XML = new XML("<data label=\"" + input + "\"/>");

                trace("Input: " + input);
                trace("Text: " + text.text().toString());
                trace("Attribute: " + attribute.@label.toString());
                trace("");
            }

            trace("Done");
        }
    }
}
