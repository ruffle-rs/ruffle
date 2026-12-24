package {
    import flash.display.Sprite;

    public class Test extends Sprite {
        public function Test() {
            var element:XML = <a b="1"><c>1</c><c>2</c></a>;

            testAllNames("XML element", element);
            testAllNames("XMLList of length 2", element.c);
            testAllNames("XMLList of length 1", element.@b);
            testAllNames("Empty XMLList", new XMLList());

            testBasicNames("XML attribute", element.@b[0]);
            testBasicNames("XML text", new XML("text"));
            testBasicNames("Empty XML", new XML());

            trace("// Done");
        }

        private function testAllNames(title:String, object:Object):void {
            trace("// " + title);

            trace("// - Numbers");
            for each (var number:Number in [0, 1, 2, 3, -1, -0.5, 0.5, 1.5, NaN, Infinity, 4294967296]) {
                test(object, String(number), number);
            }

            trace("// - Numeric strings");
            for each (var numeric:String in ["0", "1", "2", "-0", "0.5", "1.0", "01", " 1 ", "0x1", "1e0"]) {
                test(object, '"' + numeric + '"', numeric);
            }

            trace("// - Other strings");
            for each (var string:String in ["", "c", "@b", "length"]) {
                test(object, '"' + string + '"', string);
            }

            trace("// - Other values");
            test(object, "null", null);
            test(object, "undefined", undefined);
            test(object, "true", true);
            test(object, "false", false);
            test(object, "[]", []);
            test(object, "[0]", [0]);
            test(object, "{}", {});
            test(object, "<x>0</x>", <x>0</x>);
            test(object, 'new QName("", "0")', new QName("", "0"));

            trace("// - Other calls");
            trace("No argument: " + object.propertyIsEnumerable());
            trace("Object.prototype's method, \"0\": " + Object.prototype.public::propertyIsEnumerable.call(object, "0"));

            trace("");
        }

        private function testBasicNames(title:String, object:Object):void {
            trace("// " + title);

            test(object, "0", 0);
            test(object, "1", 1);
            test(object, '"0"', "0");
            test(object, '"01"', "01");
            test(object, '""', "");

            trace("");
        }

        private function test(object:Object, label:String, name:*):void {
            trace(label + ": " + object.propertyIsEnumerable(name));
        }
    }
}
