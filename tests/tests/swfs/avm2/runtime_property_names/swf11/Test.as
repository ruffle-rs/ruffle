package {
    import flash.display.MovieClip;
    import flash.utils.ByteArray;
    import flash.utils.Dictionary;

    // Tests accessing properties of different objects by names which are known
    // only at runtime. Names with the same result are grouped.
    public class Test extends MovieClip {
        private var names:Array = [
            ["'a'", "a"],
            ["'missing'", "missing"],
            ["'method'", "method"],
            ["'constant'", "constant"],
            ["'getter'", "getter"],
            ["'setter'", "setter"],
            ["''", ""],
            ["'*'", "*"],
            ["'@a'", "@a"],
            ["'ns::a'", "ns::a"],
            ["null", null],
            ["undefined", undefined],
            ["true", true],
            ["0", 0],
            ["1", 1],
            ["100", 100],
            ["-1", -1],
            ["1.5", 1.5],
            ["NaN", NaN],
            ["4294967295", 4294967295],
            ["'0'", "0"],
            ["'00'", "00"],
            ["'1.0'", "1.0"],
            ["'-1'", "-1"],
            ["'4294967295'", "4294967295"],
            ["Object", {toString: function():* { return "a"; }}],
            ["Object with null toString", {toString: function():* { return null; }}],
            ["Object with failing toString", {toString: function():* { return {}; }}],
            ["Array", ["a"]],
            ["QName a", new QName("a")],
            ["QName ns::a", new QName(new Namespace("ns"), "a")],
            ["QName *::a", new QName(null, "a")],
            ["QName *", new QName("*")]
        ];

        // Every operation uses a new object.
        private var objects:Array = [
            ["Object", function():* { return {a: 1, "": 2, "null": 3, "undefined": 4, "0": 5, "-1": 6, "1.5": 7, "true": 8}; }],
            ["Sealed", function():* { return new Sealed(); }],
            ["Dynamic", function():* { return new Dynamic(); }],
            ["Array", function():* { return ["x", "y"]; }],
            ["Vector.<int>", function():* { return new <int>[10, 20]; }],
            ["fixed Vector.<String>", function():* {
                var vector:Vector.<String> = new Vector.<String>(2, true);
                vector[0] = "x";
                vector[1] = "y";
                return vector;
            }],
            ["ByteArray", function():* {
                var bytes:ByteArray = new ByteArray();
                bytes.writeUTFBytes("ab");
                return bytes;
            }],
            ["Dictionary", function():* {
                var dictionary:Dictionary = new Dictionary();
                dictionary["a"] = 1;
                dictionary[0] = 2;
                dictionary[null] = 3;
                dictionary[undefined] = 4;
                return dictionary;
            }],
            ["String", function():* { return "ab"; }],
            ["int", function():* { return 5; }],
            ["Boolean", function():* { return true; }],
            ["Function", function():* { return function():void {}; }],
            ["Class", function():* { return Sealed; }],
            ["null", function():* { return null; }],
            ["undefined", function():* { return undefined; }]
        ];

        private var operations:Array = [
            ["get", function(object:*, key:*):* { return object[key]; }],
            ["set", function(object:*, key:*):* { object[key] = 65; return object[key]; }],
            ["delete", function(object:*, key:*):* { return (delete object[key]) + "/" + object[key]; }],
            ["in", function(object:*, key:*):* { return key in object; }],
            ["call", function(object:*, key:*):* { return object[key](); }],
            ["has", function(object:*, key:*):* { return object.hasOwnProperty(key); }]
        ];

        public function Test() {
            for each (var object:Array in objects) {
                for each (var operation:Array in operations) {
                    trace("// " + object[0] + ", " + operation[0]);
                    var results:Array = [];
                    var groups:Object = {};
                    for each (var name:Array in names) {
                        var result:String;
                        try {
                            result = describe(operation[1](object[1](), name[1]));
                        } catch (e:Error) {
                            result = Object(e).constructor + "\n  " + e.getStackTrace();
                        }
                        if (!(result in groups)) {
                            results.push(result);
                            groups[result] = [];
                        }
                        groups[result].push(name[0]);
                    }
                    for each (result in results) {
                        trace(groups[result].join(", ") + ": " + result);
                    }
                }
            }
        }

        private function describe(value:*):String {
            return value is Function ? "function" : value is String ? "'" + value + "'" : String(value);
        }
    }
}

class Sealed {
    public static const constant:int = 1;
    public var a:int = 1;
    public const constant:int = 2;

    public function method():int {
        return 3;
    }

    public function get getter():int {
        return 4;
    }

    public function set setter(value:int):void {
    }

    public static function method():int {
        return 5;
    }
}

dynamic class Dynamic extends Sealed {
}
