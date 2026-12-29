package {
    import flash.display.Sprite;

    // Tests comparing namespaces to values of other types, especially to values
    // that are equal to the namespace's URI. For reference, the same values are
    // compared to an object whose primitive value is the URI.
    public class Test extends Sprite {
        namespace declared = "http://example.org/";

        public function Test() {
            testUri("http://example.org/", "declared", declared);
            testUri("http://example.org/", "constructed", new Namespace("http://example.org/"));
            testUri("http://example.org/", "with prefix", new Namespace("prefix", "http://example.org/"));
            testUri("", "empty", new Namespace(""));
            testUri("1", "one", new Namespace("1"));
            testUri("0", "zero", new Namespace("0"));
            testUri("true", "true", new Namespace("true"));
            testUri("null", "null", new Namespace("null"));
            testUri("undefined", "undefined", new Namespace("undefined"));
            testUri("NaN", "NaN", new Namespace("NaN"));
        }

        private function testUri(uri:String, name:String, ns:*):void {
            trace("// " + name + ", URI: '" + uri + "'");
            compareAll("namespace", ns, uri);
            compareAll("reference", { valueOf: function():* { return uri; } }, uri);
        }

        private function compareAll(name:String, value:*, uri:String):void {
            compare(name + ", itself", value, value);
            compare(name + ", string", value, uri);
            compare(name + ", other string", value, "other");
            compare(name + ", object with toString", value, { toString: function():String { return uri; } });
            compare(name + ", int 0", value, 0);
            compare(name + ", int 1", value, 1);
            compare(name + ", Number 1.5", value, 1.5);
            compare(name + ", NaN", value, NaN);
            compare(name + ", true", value, true);
            compare(name + ", false", value, false);
            compare(name + ", null", value, null);
            compare(name + ", undefined", value, undefined);
            compare(name + ", QName", value, new QName(uri, "name"));
            compare(name + ", QName with the URI as the name", value, new QName("", uri));
            compare(name + ", XML text", value, new XML("<a>" + uri + "</a>"));
            compare(name + ", XML attribute", value, new XML("<a b='" + uri + "'/>").@b);
            compare(name + ", XMLList", value, new XMLList("<a>" + uri + "</a>"));
            compare(name + ", empty XMLList", value, new XMLList());
            compare(name + ", array", value, [uri]);
            compare(name + ", Namespace class", value, Namespace);
            compare(name + ", noisy object", value, {
                toString: function():String {
                    trace("toString called");
                    return uri;
                },
                valueOf: function():* {
                    trace("valueOf called");
                    return uri;
                }
            });
        }

        // Compares the values in both orders, using every way of comparing.
        private function compare(name:String, a:*, b:*):void {
            var results:Array = [
                a == b, b == a,
                a != b, b != a,
                a === b, b === a,
                [a].indexOf(b), [b].indexOf(a),
                switchMatches(a, b), switchMatches(b, a)
            ];
            trace(name + ": " + results.join(", "));
        }

        private function switchMatches(a:*, b:*):Boolean {
            switch (a) {
                case b:
                    return true;
                default:
                    return false;
            }
        }
    }
}
