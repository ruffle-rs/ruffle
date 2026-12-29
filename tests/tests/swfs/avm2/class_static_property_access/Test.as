package {
    import flash.display.Sprite;

    // Tests accessing, calling, deleting and constructing static properties
    // of a class, both existing and missing, and properties inherited from
    // prototypes.
    public class Test extends Sprite {
        public function Test() {
            var types:Array = [Statics, SubStatics, Instance];
            var names:Array = [
                "variable", "constant", "method", "getter", "setter", "accessor", "hidden", "missing", "prototype",
                "length", "toString", "hasOwnProperty", "constructor", "call", "instanceMethod", "NESTED"
            ];
            var type:*;
            var name:String;

            for each (type in types) {
                trace("// " + type);
                for each (name in names) {
                    trace(name + " in: " + (name in type) + ", own: " + type.hasOwnProperty(name)
                        + ", enumerable: " + type.propertyIsEnumerable(name));
                    run("get " + name, function():* { return type[name]; });
                    run("set " + name, function():* { return type[name] = "1"; });
                    run("get again " + name, function():* { return type[name]; });
                    run("call " + name, function():* { return type[name](1); });
                    run("construct " + name, function():* { return new type[name](1); });
                    run("delete " + name, function():* { return delete type[name]; });
                    run("increment " + name, function():* { return type[name]++; });
                }
                // The order of enumerated properties is unspecified.
                var keys:Array = [];
                for (name in type) {
                    keys.push(name);
                }
                trace("keys: " + keys.sort());
            }

            trace("// expando properties");
            type = Statics;
            run("prototype property", function():* { return type.prototype.added = 5; });
            run("get from class", function():* { return type.added; });
            run("get from instance", function():* { return new Statics().added; });
            run("prototype of Class", function():* { return Class.prototype.shared = 6; });
            run("get from class", function():* { return type.shared; });
            run("get from other class", function():* { return Test["shared"]; });
            run("get from instance", function():* { return new Statics().shared; });
            run("get from Object", function():* { return Object["shared"]; });
            run("prototype of Object", function():* { return Object.prototype.common = 7; });
            run("get from class", function():* { return type.common; });
            run("set on class", function():* { return type.common = 8; });
            run("call on class", function():* { return type.common(); });
            delete Class.prototype.shared;
            delete Object.prototype.common;

            trace("// constructor");
            run("constructor", function():* { return type.constructor; });
            run("constructor of Class", function():* { return Object(Class).constructor; });
            run("constructor of instance", function():* { return Object(new Statics()).constructor; });
            run("Class is Class", function():* { return Object(Class) is Class; });
            run("Statics is Class", function():* { return type is Class; });
            run("Statics is Function", function():* { return type is Function; });
            run("Statics instanceof Class", function():* { return type instanceof Class; });
            run("Statics instanceof Object", function():* { return type instanceof Object; });
            run("isPrototypeOf", function():* { return Class.prototype.isPrototypeOf(type); });
        }

        private function run(name:String, callback:Function):void {
            var result:String;
            try {
                var value:* = callback();
                result = typeof value + " " + value;
            } catch (e:Error) {
                result = Object(e).constructor + "\n  " + e.getStackTrace();
            }
            trace(name + ": " + result);
        }
    }
}

dynamic class Statics {
    public static var variable:int = 1;
    public static const constant:int = 2;
    public static const NESTED:Class = Instance;
    private static var hidden:int = 3;
    private static var stored:* = 4;

    public static function method(value:* = null):String {
        return "method " + value;
    }

    public static function get getter():int {
        return 5;
    }

    public static function set setter(value:*):void {
        trace("setter " + value);
    }

    public static function get accessor():* {
        return stored;
    }

    public static function set accessor(value:*):void {
        trace("accessor " + value);
        stored = value;
    }

    public function instanceMethod():void {
    }
}

class SubStatics extends Statics {
    public static var length:int = 10;
}

class Instance {
    public function instanceMethod():void {
    }
}
