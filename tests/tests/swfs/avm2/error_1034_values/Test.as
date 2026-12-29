// Checks how values and types are written in the message of error 1034, which is
// thrown when a value can't be coerced to a type.
//
// The message may contain addresses of objects, which differ between
// executions, so they're replaced with a constant.

package {
    import flash.display.MovieClip;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.IEventDispatcher;
    import flash.geom.Point;
    import flash.utils.ByteArray;
    import flash.utils.Dictionary;
    import flash.utils.Proxy;

    import pkg.PublicClass;

    public class Test extends Sprite {
        public function Test() {
            testPrimitives();
            testStrings();
            testObjects();
            testNoisyObjects();
            testArrays();
            testDates();
            testNamespaces();
            testXml();
            testFunctions();
            testClasses();
            testVectors();
            testPrototypes();
            testTargets();
            testPatchedPrototypes();
        }

        private function testPrimitives():void {
            section("primitives");
            var values:Array = [
                true, false, 0, 1, -1, 1.5, -0.1, NaN, Infinity, -Infinity,
                int.MIN_VALUE, uint.MAX_VALUE, 1e20, 1e21, 1e-6, 1e-7, 0.1 + 0.2,
                Number.MAX_VALUE, 5e-324
            ];
            for (var i:int = 0; i < values.length; i++) {
                check(String(values[i]), values[i]);
            }
            check("null", null);
            check("undefined", undefined);
            check("new Boolean", new Boolean(false));
            check("new Number", new Number(2.5));
            check("new String", new String("text"));
        }

        private function testStrings():void {
            section("strings");
            check("empty", "");
            check("number", "12");
            check("space", " ");
            check("double quote", "a\"b");
            check("single quote", "a'b");
            check("backslash", "a\\b");
            check("new line", "a\nb");
            check("tab", "a\tb");
            check("placeholders", "%1 %2");
            check("markup", "<a>&amp;</a>");
            check("not ASCII", "\u0105\u20ac");

            var long:String = "0123456789";
            for (var i:int = 0; i < 6; i++) {
                long += long;
            }
            check("long", long);
        }

        private function testObjects():void {
            section("objects");
            check("plain", {});
            check("with properties", { a: 1, name: "name" });
            check("public class in the top-level package", this);
            check("public class in a package", new PublicClass());
            check("internal class in a package", PublicClass.createInternal());
            check("class outside of a package", new Outside());
            check("RegExp", /a/g);
            check("Dictionary", new Dictionary());
            check("ByteArray", new ByteArray());
            check("MovieClip", new MovieClip());
            check("Event", new Event("type"));
            check("Error", new Error("message", 5));
            check("ReferenceError", new ReferenceError("message"));
            check("Error subclass", new NoisyError());
            check("Math", Math);
            check("global object", (function():* { return this; })());
            check("arguments", arguments);
        }

        // Objects that trace when they're converted, which shows whether
        // writing the message runs any code.
        private function testNoisyObjects():void {
            section("noisy objects");
            check("class", new Noisy());
            check("subclass", new NoisySubclass());
            check("throwing", new Throwing());
            check("proxy", new NoisyProxy());

            var own:Object = {};
            own.toString = function():String { trace("own toString"); return "own"; };
            own.valueOf = function():Object { trace("own valueOf"); return "own"; };
            own.toJSON = function(key:String):Object { trace("own toJSON"); return "own"; };
            check("own functions", own);

            var broken:Object = {};
            broken.toString = null;
            broken.valueOf = null;
            check("null instead of functions", broken);

            var named:Object = {};
            named.constructor = Point;
            check("own constructor property", named);
        }

        private function testArrays():void {
            section("arrays");
            check("empty", []);
            check("one element", [16]);
            check("more elements", [1, "two", null]);
            check("nested", [[1], [2]]);
            check("noisy elements", [new Noisy(), new Noisy()]);
            check("only a length", new Array(5));

            var properties:Array = [];
            properties["name"] = "value";
            properties.toString = function():String { trace("own toString"); return "own"; };
            properties.public::join = function(separator:* = null):String { trace("own join"); return "own"; };
            check("own functions", properties);

            var cyclic:Array = [];
            cyclic.push(cyclic);
            check("containing itself", cyclic);

            check("subclass", new PlainArray());
            check("noisy subclass", new NoisyArray(1, 2));
        }

        private function testDates():void {
            section("dates");
            check("winter", new Date(2009, 1, 27, 3, 4, 5));
            check("summer", new Date(2020, 6, 1, 23, 59, 59, 999));
            check("before 1970", new Date(1950, 11, 31, 12, 0, 0));
            check("one digit year", new Date(-62008640000000));
            check("negative year", new Date(-69991360000000));
            check("five digit year", new Date(299982720000000));
            check("NaN", new Date(NaN));
            check("out of range", new Date(1e20));

            var properties:Object = new Date(2009, 1, 27, 3, 4, 5);
            properties.public::toString = function():String { trace("own toString"); return "own"; };
            properties.public::valueOf = function():Object { trace("own valueOf"); return 1; };
            check("own functions", properties);
        }

        private function testNamespaces():void {
            section("namespaces");
            check("URI", new Namespace("http://example.org/"));
            check("prefix and URI", new Namespace("prefix", "http://example.org/"));
            check("empty prefix", new Namespace("", ""));
            check("empty URI", new Namespace(""));
            check("no arguments", new Namespace());
            check("null", new Namespace(null));
            check("undefined", new Namespace(undefined));
            check("quotes", new Namespace("a\"b"));
            check("declared with a URI", declared);
            check("declared without a URI", Outside.ns);

            var noisy:Namespace = new Namespace(new Noisy());
            trace("(created from a noisy object)");
            check("noisy", noisy);

            check("QName", new QName("http://example.org/", "name"));
            check("QName without a namespace", new QName("name"));
            check("QName with any namespace", new QName(null, "*"));
        }

        private function testXml():void {
            section("XML");
            check("element", <a b="c">text</a>);
            check("text", new XML("text"));
            check("attribute", (<a b="c"/>).@b);
            check("comment", new XML("<!-- comment -->"));
            check("no nodes", new XML());
            check("list", (<a><b/><b/></a>).b);
            check("empty list", new XMLList());
            check("list with one element", (<a><b>text</b></a>).b);
        }

        private function testFunctions():void {
            section("functions");
            var literal:Function = function():void {};
            check("literal", literal);
            check("named literal", function named():void {});
            check("with arguments", function(a:int, ...rest):int { return a; });
            check("nested", createFunction());
            check("new Function", new Function());

            function inner():void {}
            check("inner", inner);

            var properties:Function = function():void {};
            Object(properties).toString = function():String { trace("own toString"); return "own"; };
            Object(properties).valueOf = function():Object { trace("own valueOf"); return "own"; };
            check("own functions", properties);

            var constructor:Function = function():void { this.a = 1; };
            check("object created by a function", new constructor());
        }

        private function createFunction():Function {
            return function():Function {
                return function():void {};
            }();
        }

        private function testClasses():void {
            section("classes");
            check("Object", Object);
            check("Class", Class);
            check("Function", Function);
            check("Array", Array);
            check("Date", Date);
            check("Namespace", Namespace);
            check("int", int);
            check("Point", Point);
            check("interface", IEventDispatcher);
            check("public class in the top-level package", Test);
            check("public class in a package", PublicClass);
            check("internal class in a package", PublicClass.getInternalClass());
            check("class outside of a package", Outside);
            check("noisy class", NoisyClass);
        }

        private function testVectors():void {
            section("vectors");
            check("int", new <int>[1, 2]);
            check("uint", new <uint>[1, 2]);
            check("Number", new <Number>[1, 2]);
            check("any", new <*>[1, "two"]);
            check("String", new <String>["one"]);
            check("Object", new <Object>[new Noisy()]);
            check("Point", new Vector.<Point>());
            check("class outside of a package", new Vector.<Outside>());
            check("nested", new Vector.<Vector.<int>>());
            check("nested Point", new Vector.<Vector.<Point>>());
            check("fixed", new Vector.<int>(3, true));

            check("Vector.<int> class", Vector.<int>);
            check("Vector.<*> class", Vector.<*>);
            check("Vector.<Point> class", Vector.<Point>);
            check("Vector.<Outside> class", Vector.<Outside>);
            check("Vector.<Vector.<int>> class", Vector.<Vector.<int>>);
        }

        private function testPrototypes():void {
            section("prototypes");
            var classes:Array = [
                Object, Class, Function, Array, Date, Boolean, Number, int, String,
                Namespace, QName, XML, XMLList, RegExp, Error, Point, Outside, PlainArray
            ];
            for (var i:int = 0; i < classes.length; i++) {
                check(String(classes[i]), classes[i].prototype);
            }
        }

        private function testTargets():void {
            section("targets");
            checkCall("Class", function(value:*):void { var typed:Class = value; });
            checkCall("Function", function(value:*):void { var typed:Function = value; });
            checkCall("Array", function(value:*):void { var typed:Array = value; });
            checkCall("Date", function(value:*):void { var typed:Date = value; });
            checkCall("Namespace", function(value:*):void { var typed:Namespace = value; });
            checkCall("XML", function(value:*):void { var typed:XML = value; });
            checkCall("Sprite", function(value:*):void { var typed:Sprite = value; });
            checkCall("interface", function(value:*):void { var typed:IEventDispatcher = value; });
            checkCall("public class in the top-level package", function(value:*):void { var typed:Test = value; });
            checkCall("public class in a package", function(value:*):void { var typed:PublicClass = value; });
            checkCall("internal class in a package", PublicClass.coerceToInternal);
            checkCall("class outside of a package", function(value:*):void { var typed:Outside = value; });
            checkCall("Vector.<int>", function(value:*):void { var typed:Vector.<int> = value; });
            checkCall("Vector.<*>", function(value:*):void { var typed:Vector.<*> = value; });
            checkCall("Vector.<Point>", function(value:*):void { var typed:Vector.<Point> = value; });
            checkCall("Vector.<Outside>", function(value:*):void { var typed:Vector.<Outside> = value; });
            checkCall("Vector.<Vector.<int>>", function(value:*):void { var typed:Vector.<Vector.<int>> = value; });

            // Other ways to coerce a value.
            checkCall("call of a class", function(value:*):void { Point(value); });
            checkCall("argument", function(value:*):void { takesPoint(value); });
            checkCall("return value", function(value:*):void { returnsPoint(value); });
            checkCall("argument of a builtin", function(value:*):void { new Point().add(value); });
            checkCall("property of a builtin", function(value:*):void { new Sprite().hitArea = value; });
            checkCall("element of a vector", function(value:*):void { new Vector.<Point>(1)[0] = value; });
        }

        // Affects everything that runs later, so it has to be the last one.
        private function testPatchedPrototypes():void {
            section("patched prototypes");
            var classes:Array = [Object, Array, Date, Function, Namespace, Class];
            for (var i:int = 0; i < classes.length; i++) {
                patch(classes[i], "toString");
                patch(classes[i], "valueOf");
            }
            check("Object", {});
            check("Array", [1]);
            check("Date", new Date(2009, 1, 27));
            check("Function", function():void {});
            check("Namespace", new Namespace("uri"));
            check("Class", Point);
        }

        private function patch(patched:Class, name:String):void {
            patched.prototype.public::[name] = function():String {
                trace("patched " + name);
                return "patched";
            };
        }

        private function takesPoint(value:Point):void {
        }

        private function returnsPoint(value:*):Point {
            return value;
        }

        private function section(name:String):void {
            trace("=== " + name + " ===");
        }

        private function check(name:String, value:*):void {
            run(name, coerce, value);
        }

        private function checkCall(name:String, code:Function):void {
            run(name, code, new Noisy());
        }

        private function coerce(value:*):void {
            var point:Point = value;
        }

        private function run(name:String, code:Function, value:*):void {
            trace("-- " + name);
            try {
                code(value);
                trace("no error");
            } catch (e:*) {
                trace(e.message.replace(/@[0-9a-f]+/gi, "@ADDRESS"));
            }
        }
    }
}

namespace declared = "http://example.org/declared";

class Outside {
    namespace undeclared;

    public static function get ns():Namespace {
        return undeclared;
    }
}

class Noisy {
    public function toString():String {
        trace("Noisy.toString");
        return "noisy string";
    }

    public function valueOf():Object {
        trace("Noisy.valueOf");
        return "noisy value";
    }
}

class NoisySubclass extends Noisy {
}

class NoisyClass {
    public static function toString():String {
        trace("NoisyClass.toString");
        return "noisy string";
    }

    public static function valueOf():Object {
        trace("NoisyClass.valueOf");
        return "noisy value";
    }
}

class Throwing {
    public function toString():String {
        throw new Error("toString");
    }

    public function valueOf():Object {
        throw new Error("valueOf");
    }
}

class NoisyError extends Error {
    public function NoisyError() {
        super("message", 7);
        name = "NoisyError name";
    }

    public function toString():String {
        trace("NoisyError.toString");
        return "noisy string";
    }
}

dynamic class PlainArray extends Array {
}

dynamic class NoisyArray extends Array {
    public function NoisyArray(...rest) {
        super();
        push.apply(this, rest);
    }

    public function toString():String {
        trace("NoisyArray.toString");
        return "noisy string";
    }

    public function valueOf():Object {
        trace("NoisyArray.valueOf");
        return "noisy value";
    }
}

import flash.utils.Proxy;
import flash.utils.flash_proxy;

dynamic class NoisyProxy extends Proxy {
    override flash_proxy function getProperty(name:*):* {
        trace("NoisyProxy.getProperty " + name);
        return undefined;
    }

    override flash_proxy function callProperty(name:*, ...rest):* {
        trace("NoisyProxy.callProperty " + name);
        return "noisy string";
    }
}
