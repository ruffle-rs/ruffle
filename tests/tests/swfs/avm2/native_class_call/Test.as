package {
    import flash.display.Sprite;
    import flash.geom.Point;
    import flash.utils.ByteArray;
    import flash.utils.Dictionary;

    // Tests calling classes as functions indirectly, i.e. using
    // Function-like methods, callbacks, and variables without a type.
    public class Test extends Sprite {
        public function Test() {
            var classes:Array = [
                int, uint, Number, Boolean, String, Object, Array, Function, Date, RegExp, Error, TypeError, Class,
                Namespace, QName, XML, XMLList, Math, JSON, Vector, Vector.<int>, Point, ByteArray, Dictionary, TestClass
            ];
            var values:Array = [
                undefined, null, true, 0, -1.5, 4294967296.5, NaN, "", " 12 ", "0x1f", "<a/>", "text", {}, [1, 2],
                new Convertible()
            ];

            for each (var type:* in classes) {
                trace("// " + type);
                run("no arguments", function():* { return type(); });
                for each (var value:* in values) {
                    run(describe(value), function():* { return type(value); });
                }
                run("two arguments", function():* { return type(1, 2); });
                run("three arguments", function():* { return type("a", "b", "c"); });
            }

            for each (type in [int, String, Function, TestClass]) {
                trace("// methods of " + type);
                run("map", function():* { return ["1", null, 2.5].map(type); });
                run("call", function():* { return type.call(null, "3"); });
                run("apply", function():* { return type.apply(null, ["4"]); });
            }
        }

        private function run(name:String, callback:Function):void {
            var result:String;
            try {
                result = describe(callback());
            } catch (e:Error) {
                // Addresses are different every time.
                result = Object(e).constructor + "\n  " + e.getStackTrace().replace(/@[0-9a-f]+/, "@address");
            }
            trace(name + ": " + result);
        }

        private function describe(value:*):String {
            if (value is Convertible) {
                return "convertible";
            }
            if (value is Date) {
                return "date";
            }
            if (value is String && value.indexOf("GMT") != -1) {
                return "string with a date";
            }
            if (value is Array) {
                return "array " + value.length + " " + value.map(function(v:*, i:int, a:Array):String {
                    return describe(v);
                }).join("|");
            }
            if (value is XML || value is XMLList) {
                return typeof value + " " + value.toXMLString();
            }
            return typeof value + " " + value;
        }
    }
}

class TestClass {
}

class Convertible {
    public function valueOf():Object {
        return "7";
    }

    public function toString():String {
        return "8";
    }
}
