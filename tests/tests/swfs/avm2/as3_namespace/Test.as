package {
    import flash.display.Sprite;
    import flash.system.ApplicationDomain;
    import flash.utils.describeType;
    import flash.utils.flash_proxy;
    import flash.utils.getQualifiedClassName;

    // Tests using the global "AS3" namespace as a value, compared to other
    // namespaces: a builtin one from a package, one declared by the SWF (with
    // the same URI as "AS3"), and ones constructed at runtime.
    public class Test extends Sprite {
        namespace declared = "http://adobe.com/AS3/2006/builtin";

        public function Test() {
            var domain:ApplicationDomain = ApplicationDomain.currentDomain;

            testNamespace("AS3", AS3);
            testNamespace("AS3 from getDefinition", domain.getDefinition("AS3"));
            testNamespace("flash_proxy", flash_proxy);
            testNamespace("declared", declared);
            testNamespace("constructed", new Namespace("http://adobe.com/AS3/2006/builtin"));
            testNamespace("constructed from AS3", new Namespace(AS3));
            testNamespace("constructed with prefix", new Namespace("prefix", AS3));

            trace("// Comparisons with AS3");
            testEquality("AS3 from getDefinition", domain.getDefinition("AS3"));
            testEquality("flash_proxy", flash_proxy);
            testEquality("URI", "http://adobe.com/AS3/2006/builtin");

            trace("// Accessing properties using AS3");
            run("call", function():* {
                var array:* = [1, 2, 3];
                return array.AS3::pop();
            });
            run("call through a typed variable", function():* {
                var array:* = [1, 2, 3];
                var ns:Namespace = AS3;
                return array.ns::pop();
            });
            run("call through an untyped variable", function():* {
                var array:* = [1, 2, 3];
                var ns:* = AS3;
                return array.ns::pop();
            });
            run("QName", function():* {
                var array:* = [1, 2, 3];
                return array[new QName(AS3, "pop")]();
            });
            run("QName uri", function():* {
                return new QName(AS3, "pop").uri;
            });
        }

        private function testNamespace(name:String, value:*):void {
            trace("// " + name);
            run("typeof", function():* { return typeof value; });
            run("is Namespace", function():* { return value is Namespace; });
            run("as Namespace", function():* { return value as Namespace; });
            run("instanceof Namespace", function():* { return value instanceof Namespace; });
            run("coerced to Namespace", function():* {
                var typed:Namespace = value;
                return typed;
            });
            run("constructor", function():* { return value.constructor; });
            run("class name", function():* { return getQualifiedClassName(value); });
            run("isPrototypeOf", function():* { return Namespace.prototype.isPrototypeOf(value); });
            run("describeType", function():* { return describeType(value).@name; });
            run("uri", function():* { return value.uri; });
            run("prefix", function():* { return value.prefix; });
            run("missing property", function():* { return value.missing; });
            run("set property", function():* {
                value.missing = 1;
                return value.missing;
            });
            run("String", function():* { return String(value); });
            run("toString", function():* { return value.toString(); });
            run("valueOf", function():* { return value.valueOf(); });
            run("concatenation", function():* { return "<" + value + ">"; });
            run("for in", function():* {
                var result:Array = [];
                for (var key:* in value) {
                    result.push(key + "=" + value[key]);
                }
                return result.sort().join(", ");
            });
        }

        private function testEquality(name:String, value:*):void {
            run(name + " ==", function():* { return value == AS3; });
            run(name + " ===", function():* { return value === AS3; });
        }

        private function run(name:String, f:Function):void {
            try {
                var result:* = f();
                trace(name + ": " + result + " (" + typeof result + ")");
            } catch (e:*) {
                trace(name + ": " + Object(e).constructor);
                trace(e.getStackTrace());
            }
        }
    }
}
