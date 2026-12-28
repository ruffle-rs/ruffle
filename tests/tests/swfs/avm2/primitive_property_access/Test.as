package {
    import flash.display.Sprite;

    // Tests accessing properties of primitive values in every possible way.
    //
    // Properties include getters without a setter, methods, constants, and
    // properties defined by the class or by its prototype chain only, or not
    // defined at all. Instances of a sealed and of a dynamic class are included
    // for comparison. So are null and undefined when testing enumeration, and
    // methods which accept any value as `this`.
    public class Test extends Sprite {
        private static const VALUES:Array = [
            "int", "Number", "Boolean", "String", "sealed", "dynamic", "null", "undefined"
        ];

        private static const PROPERTIES:Array = [
            "missing", "length", "toString", "charAt", "constructor", "prototype", "onPrototype",
            "onObjectPrototype", "own", "variable", "constant", "getter", "setter", "method", "0", ""
        ];

        // Properties defined only by the classes used for comparison.
        private static const CLASS_PROPERTIES:Array = [
            "own", "variable", "constant", "getter", "setter", "method"
        ];
        private static const PRIMITIVES:Array = ["int", "Number", "Boolean", "String"];

        public function Test() {
            for each (var type:Class in [Number, Boolean, String, Sealed, Dynamic]) {
                type.prototype.onPrototype = function(...args):String {
                    return "onPrototype(" + args + ")";
                };
            }
            // It's not enumerable, as it would be visited by the loops below.
            Object.prototype.onObjectPrototype = "value";
            Object.prototype.setPropertyIsEnumerable("onObjectPrototype", false);

            var operations:Array = [
                "get", "set", "delete", "in", "call", "construct", "increment",
                "hasOwnProperty", "propertyIsEnumerable"
            ];
            for each (var operation:String in operations) {
                trace("// " + operation);
                for each (var name:String in VALUES.slice(0, 6)) {
                    for each (var property:String in PROPERTIES) {
                        if (PRIMITIVES.indexOf(name) >= 0 && CLASS_PROPERTIES.indexOf(property) >= 0) {
                            continue;
                        }
                        test(operation, name, property);
                    }
                }
            }

            testStaticNames();
            testSetPropertyIsEnumerable();
            testEnumeration();

            delete Object.prototype.onObjectPrototype;
            trace("// Done");
        }

        private function test(operation:String, name:String, property:String):void {
            var value:* = create(name);
            attempt(name + ", " + quote(property), function():* {
                switch (operation) {
                    case "get": return value[property];
                    case "set": return value[property] = 5;
                    case "delete": return delete value[property];
                    case "in": return property in value;
                    case "call": return value[property](1);
                    case "construct": return new (value[property])(1);
                    case "increment": return value[property]++;
                    case "hasOwnProperty": return value.hasOwnProperty(property);
                    case "propertyIsEnumerable": return value.propertyIsEnumerable(property);
                }
            });
            // Operations return the same value even if they had no effect.
            if (["set", "delete", "increment"].indexOf(operation) >= 0 && PRIMITIVES.indexOf(name) < 0) {
                attempt("  afterwards", function():* {
                    return value[property];
                });
            }
        }

        // The same, but names of properties are known at compile time.
        private function testStaticNames():void {
            for each (var name:String in VALUES.slice(0, 6)) {
                trace("// static names, " + name);
                attemptOn(name, "get missing", function(value:*):* { return value.missing; });
                attemptOn(name, "get length", function(value:*):* { return value.length; });
                attemptOn(name, "set missing", function(value:*):* { value.missing = 5; return value.missing; });
                attemptOn(name, "set length", function(value:*):* { value.length = 5; return value.length; });
                attemptOn(name, "set toString", function(value:*):* { value.toString = 5; return value.toString; });
                attemptOn(name, "set onPrototype", function(value:*):* { value.onPrototype = 5; return value.onPrototype; });
                attemptOn(name, "set constant", function(value:*):* { value.constant = 5; return value.constant; });
                attemptOn(name, "set method", function(value:*):* { value.method = 5; return value.method; });
                attemptOn(name, "get setter", function(value:*):* { return value.setter; });
                attemptOn(name, "call missing", function(value:*):* { return value.missing(); });
                attemptOn(name, "call length", function(value:*):* { return value.length(); });
                attemptOn(name, "call setter", function(value:*):* { return value.setter(); });
                attemptOn(name, "call onPrototype", function(value:*):* { return value.onPrototype(1, 2); });
                attemptOn(name, "construct missing", function(value:*):* { return new value.missing(); });
                attemptOn(name, "construct length", function(value:*):* { return new value.length(); });
                attemptOn(name, "construct setter", function(value:*):* { return new value.setter(); });
                attemptOn(name, "construct method", function(value:*):* { return new value.method(); });
                attemptOn(name, "construct onPrototype", function(value:*):* { return Object(new value.onPrototype()).constructor; });
                attemptOn(name, "delete missing", function(value:*):* { return delete value.missing; });
                attemptOn(name, "delete length", function(value:*):* { return delete value.length; });
                attemptOn(name, "get attribute", function(value:*):* { return value.@missing; });
                attemptOn(name, "set attribute", function(value:*):* { value.@missing = 5; return value.@missing; });
                attemptOn(name, "get descendants", function(value:*):* { return value..missing; });
            }
        }

        // Every case uses a new value, as the previous ones may have modified it.
        private static function attemptOn(name:String, label:String, callback:Function):void {
            attempt(label, function():* {
                return callback(create(name));
            });
        }

        private function testSetPropertyIsEnumerable():void {
            var set:Function = Object.prototype.setPropertyIsEnumerable;
            var get:Function = Object.prototype.propertyIsEnumerable;
            for each (var name:String in VALUES) {
                trace("// setPropertyIsEnumerable, " + name);
                for each (var property:* in ["missing", "own", "length", "toString", "", null, undefined, 0]) {
                    for each (var enumerable:Boolean in [false, true]) {
                        var value:* = create(name);
                        attempt("set " + quote(property) + " " + enumerable, function():* {
                            return set.call(value, property, enumerable);
                        });
                        attempt("get " + quote(property), function():* {
                            return get.call(value, property);
                        });
                        if (value != null) {
                            // The method of the class instead of the prototype.
                            attempt("get " + quote(property) + " directly", function():* {
                                return value.propertyIsEnumerable(property);
                            });
                        }
                    }
                }
            }
        }

        private function testEnumeration():void {
            for each (var name:String in VALUES) {
                trace("// enumeration, " + name);
                var value:* = create(name);
                attempt("for in", function():* {
                    var names:Array = [];
                    for (var property:* in value) {
                        names.push(quote(property));
                    }
                    return names.sort().join(" ");
                });
                attempt("for each", function():* {
                    var count:int = 0;
                    for each (var item:* in value) {
                        count++;
                    }
                    return count;
                });
            }
        }

        private static function create(name:String):* {
            switch (name) {
                case "int": return 5;
                case "Number": return 1.5;
                case "Boolean": return true;
                case "String": return "text";
                case "sealed": return new Sealed();
                case "dynamic":
                    var object:Dynamic = new Dynamic();
                    object.own = "own";
                    return object;
                case "null": return null;
                default: return undefined;
            }
        }

        private static function attempt(label:String, callback:Function):void {
            try {
                trace(label + " -> " + quote(callback()));
            } catch (e:*) {
                trace(label + " -> " + Object(e).constructor);
                // Only the top frame is traced, to keep the output short.
                trace("  " + (e is Error ? e.getStackTrace().split("\n").slice(0, 2).join("\n") : e));
            }
        }

        private static function quote(value:*):String {
            return value is String ? "\"" + value + "\"" : String(value);
        }
    }
}

class Sealed {
    public var variable:* = "variable";
    public const constant:* = "constant";
    public function get getter():* { return "getter"; }
    public function set setter(value:*):void {}
    public function method(...args):* { return "method(" + args + ")"; }
}

dynamic class Dynamic extends Sealed {
}
