package {
    import flash.display.MovieClip;

    // Tests calling methods from prototypes of int, uint, Number, Boolean,
    // String and Object on values of other types.
    public class Test extends MovieClip {
        private var receivers:Array = [
            ["int", 5],
            ["negative int", -5],
            ["uint", uint(4294967295)],
            ["Number", 2.5],
            ["NaN", NaN],
            ["Infinity", Infinity],
            ["Boolean", true],
            ["String", "12.5"],
            ["null", null],
            ["undefined", undefined],
            ["Object", {}],
            ["Object with valueOf", {valueOf: function():* { return 7; }}],
            ["Array", [3]],
            ["Date", new Date(0)],
            ["Class", int],
            ["Number.prototype", Number.prototype],
            ["int.prototype", int.prototype],
            ["String.prototype", String.prototype],
            ["Boolean.prototype", Boolean.prototype]
        ];

        public function Test() {
            test("int", int, "toString");
            test("int", int, "toString", 16);
            test("int", int, "valueOf");
            test("int", int, "toFixed", 2);
            test("int", int, "toExponential", 2);
            test("int", int, "toPrecision", 3);

            test("uint", uint, "toString");
            test("uint", uint, "toString", 16);
            test("uint", uint, "valueOf");
            test("uint", uint, "toFixed", 2);
            test("uint", uint, "toExponential", 2);
            test("uint", uint, "toPrecision", 3);

            test("Number", Number, "toString");
            test("Number", Number, "toString", 16);
            test("Number", Number, "toLocaleString");
            test("Number", Number, "valueOf");
            test("Number", Number, "toFixed", 2);
            test("Number", Number, "toExponential", 2);
            test("Number", Number, "toPrecision", 3);

            test("Boolean", Boolean, "toString");
            test("Boolean", Boolean, "valueOf");

            test("String", String, "toString");
            test("String", String, "valueOf");

            test("Object", Object, "toString");
            test("Object", Object, "toLocaleString");
            test("Object", Object, "valueOf");
        }

        private function test(name:String, cls:Class, method:String, ...args):void {
            trace("// " + name + ".prototype." + method + "(" + args + ")");
            var func:* = cls.prototype[method];
            trace(typeof func);
            if (func == null) {
                return;
            }
            for each (var receiver:Array in receivers) {
                try {
                    var result:* = func.apply(receiver[1], args);
                    trace(receiver[0] + ": " + describe(result));
                } catch (e:Error) {
                    trace(receiver[0] + ": " + Object(e).constructor + "\n  " + e.getStackTrace());
                }
            }
        }

        private function describe(value:*):String {
            if (value is Date) {
                return "Date " + value.time;
            }
            return typeof value + " " + value;
        }
    }
}
