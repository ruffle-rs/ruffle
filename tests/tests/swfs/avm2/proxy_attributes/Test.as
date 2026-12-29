package {
    import flash.display.Sprite;

    // Tests how E4X operators and unusual names are passed to methods of Proxy.
    //
    // Every overridden method traces the name it receives, together with the
    // result of isAttribute for that name.
    public class Test extends Sprite {
        namespace ns = "http://example.org/ns";

        public function Test() {
            var proxy:* = new TestProxy();
            var values:Array = [
                "name", "", "*", "@name", "a b", 0, -1, 1.5, NaN, true, null, undefined, {}, ["a", "b"],
                new QName("qname"), new QName("", "qname"), new QName("uri", "qname"), new QName("uri", "*"),
                new QName(null, "qname"), new QName("@qname"), new QName(ns, "qname"), <name/>, <a>text</a>,
                <a b="c"/>.@b, new Namespace("uri")
            ];
            var value:*;

            section("static names");
            run("get", function():* { return proxy.name; });
            run("get attribute", function():* { return proxy.@name; });
            run("get all attributes", function():* { return proxy.@*; });
            run("get wildcard", function():* { return proxy.*; });
            run("get with namespace", function():* { return proxy.ns::name; });
            run("get attribute with namespace", function():* { return proxy.@ns::name; });
            run("get all attributes with namespace", function():* { return proxy.@ns::*; });
            run("get with any namespace", function():* { return proxy.*::name; });
            run("set", function():* { return proxy.name = 1; });
            run("set attribute", function():* { return proxy.@name = 1; });
            run("set attribute with namespace", function():* { return proxy.@ns::name = 1; });
            run("delete", function():* { return delete proxy.name; });
            run("delete attribute", function():* { return delete proxy.@name; });
            run("delete with namespace", function():* { return delete proxy.ns::name; });
            run("call", function():* { return proxy.name(1, 2); });
            run("call with namespace", function():* { return proxy.ns::name(1, 2); });
            run("descendants", function():* { return proxy..name; });
            run("attribute descendants", function():* { return proxy..@name; });
            run("descendants with namespace", function():* { return proxy..ns::name; });
            run("all descendants", function():* { return proxy..*; });
            run("increment", function():* { return proxy.name++; });
            run("increment attribute", function():* { return ++proxy.@name; });

            section("runtime names");
            for each (value in values) {
                var name:String = describe(value);
                run("get " + name, function():* { return proxy[value]; });
                run("get attribute " + name, function():* { return proxy.@[value]; });
                run("in " + name, function():* { return value in proxy; });
            }

            section("runtime names, other operators");
            for each (value in ["name", 5, new QName("uri", "qname"), {}]) {
                name = describe(value);
                run("set " + name, function():* { return proxy[value] = 1; });
                run("set attribute " + name, function():* { return proxy.@[value] = 1; });
                run("delete " + name, function():* { return delete proxy[value]; });
                run("delete attribute " + name, function():* { return delete proxy.@[value]; });
                run("call " + name, function():* { return proxy[value](1); });
            }

            section("isAttribute");
            for each (value in values.concat([new Object(), proxy])) {
                run(describe(value), function():* { return proxy.checkAttribute(value); });
            }
        }

        private function section(title:String):void {
            trace("// " + title);
        }

        private function run(title:String, callback:Function):void {
            trace(title);
            try {
                trace("  returned " + describe(callback()));
            } catch (e:Error) {
                trace("  " + Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
        }
    }
}

import flash.utils.Proxy;
import flash.utils.flash_proxy;

function describe(value:*):String {
    if (value is QName) {
        return "QName(" + value.uri + ", " + value.localName + ")";
    } else if (value is Namespace) {
        return "Namespace(" + value + ")";
    } else if (value is XML) {
        return "XML(" + value.toXMLString() + ")";
    } else if (value is XMLList) {
        return "XMLList(" + value.toXMLString() + ")";
    } else if (value is String) {
        return "\"" + value + "\"";
    } else if (value is Array) {
        return "[" + value + "]";
    } else if (value is Proxy) {
        return "Proxy";
    }
    return String(value);
}

dynamic class TestProxy extends Proxy {
    private function log(method:String, name:*):void {
        trace("  " + method + ": " + describe(name) + ", isAttribute: " + flash_proxy::isAttribute(name));
    }

    public function checkAttribute(name:*):Boolean {
        return flash_proxy::isAttribute(name);
    }

    override flash_proxy function getProperty(name:*):* {
        log("getProperty", name);
        return "value";
    }

    override flash_proxy function setProperty(name:*, value:*):void {
        log("setProperty", name);
        trace("  value: " + describe(value));
    }

    override flash_proxy function deleteProperty(name:*):Boolean {
        log("deleteProperty", name);
        return true;
    }

    override flash_proxy function hasProperty(name:*):Boolean {
        log("hasProperty", name);
        return true;
    }

    override flash_proxy function callProperty(name:*, ...args):* {
        log("callProperty", name);
        trace("  arguments: " + args);
        return "called";
    }

    override flash_proxy function getDescendants(name:*):* {
        log("getDescendants", name);
        return "descendants";
    }
}
