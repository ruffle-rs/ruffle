// Checks how methods extracted from objects are written in the message of error
// 1034, which is thrown when a value can't be coerced to a type.
//
// The message may contain addresses of objects, which differ between
// executions, so they're replaced with a constant.

package {
    import flash.display.Sprite;
    import flash.geom.Point;
    import flash.utils.ByteArray;
    import flash.utils.getTimer;

    import pkg.Methods;
    import pkg.packageFunction;

    public class Test extends Sprite {
        public function Test() {
            testAccess();
            testClasses();
            testReceivers();
            testBuiltins();
            testNested();
        }

        // Methods with different access.
        private function testAccess():void {
            section("access");
            check("public", publicMethod);
            check("private", privateMethod);
            check("protected", protectedMethod);
            check("internal", internalMethod);
            check("namespace", custom::namespaceMethod);
            check("public static", publicStatic);
            check("private static", privateStatic);
            check("with arguments", withArguments);
            check("getter that returns a function", getter);
            check("getter that returns a method", methodGetter);
            check("script function", scriptFunction);
            check("package function", packageFunction);
        }

        public function publicMethod():void {}
        private function privateMethod():void {}
        protected function protectedMethod():void {}
        internal function internalMethod():void {}
        custom function namespaceMethod():void {}
        public static function publicStatic():void {}
        private static function privateStatic():void {}
        public function withArguments(a:int, b:String = "b", ...rest):int { return a; }
        public function get getter():Function { return function():void {}; }
        public function get methodGetter():Function { return privateMethod; }

        // Methods of different classes, also inherited and overridden ones.
        private function testClasses():void {
            section("classes");
            check("public class in a package", Methods.create().method);
            check("internal class in a package", Methods.getInternalMethod());
            check("static, public class in a package", Methods.create);
            check("static, internal class in a package", Methods.getInternalStaticMethod());

            check("base", new Base().inherited);
            var derived:Derived = new Derived();
            check("inherited", derived.inherited);
            check("overridden", derived.overridden);
            check("super", derived.getSuper());
            check("interface", Interface(derived).fromInterface);
            check("static of a base class", Base.staticMethod);
        }

        // Methods bound to different types of objects.
        private function testReceivers():void {
            section("receivers");
            check("array", [1, 2].push);
            check("array subclass", new ArrayWithMethod().method);
            check("date", new Date(2009, 1, 27, 3, 4, 5).getTime);
            check("invalid date", new Date(NaN).getTime);
            check("class", Date.parse);
            check("function", (function():void {}).call);
            check("noisy object", new Noisy().toString);
            check("string", "text".charAt);
            check("string with quotes", "a\"b".charAt);
            check("empty string", "".charAt);
            check("int", (5).toFixed);
            check("negative int", (-5).toFixed);
            check("large int", (1 << 30).toFixed);
            check("Number", (1.5).toFixed);
            check("NaN", NaN.toFixed);
            check("Boolean", true.AS3::valueOf);
            check("XML", (<a b="c">text</a>).AS3::toXMLString);
            check("XMLList", new XMLList("<a/><b/>").AS3::toXMLString);
            check("QName", new QName("uri", "name").AS3::toString);
            check("Namespace", new Namespace("uri").AS3::toString);
            check("RegExp", /a/g.exec);
            check("vector", new <int>[1].push);
            check("Error", new Error("message").getStackTrace);
        }

        private function testBuiltins():void {
            section("builtins");
            check("trace", trace);
            check("getTimer", getTimer);
            check("parseInt", parseInt);
            check("Math.sin", Math.sin);
            check("String.fromCharCode", String.AS3::fromCharCode);
            check("Point.distance", Point.distance);
            check("Point.add", new Point().add);
            check("ByteArray.readInt", new ByteArray().readInt);
            check("Sprite.addChild", this.addChild);
            check("Object.hasOwnProperty", {}.AS3::hasOwnProperty);
            check("prototype function", {}.toString);
            check("hasOwnProperty from the prototype", {}.hasOwnProperty);
        }

        // Methods of extracted methods.
        private function testNested():void {
            section("nested");
            check("call", publicMethod.call);
            check("call of call", publicMethod.call.call);
            check("call of a static method", publicStatic.call);
            check("call of a method of an array", [].push.apply);
        }

        private function section(name:String):void {
            trace("=== " + name + " ===");
        }

        private function check(name:String, value:*):void {
            trace("-- " + name);
            try {
                var point:Point = value;
                trace("no error");
            } catch (e:*) {
                trace(e.message.replace(/@[0-9a-f]+/gi, "@ADDRESS"));
            }
        }
    }
}

namespace custom = "http://example.org/custom";

function scriptFunction():void {
}

interface Interface {
    function fromInterface():void;
}

class Base {
    public static function staticMethod():void {}
    public function inherited():void {}
    public function overridden():void {}
}

class Derived extends Base implements Interface {
    override public function overridden():void {}
    public function fromInterface():void {}
    public function getSuper():Function { return super.overridden; }
}

dynamic class ArrayWithMethod extends Array {
    public function method():void {}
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
