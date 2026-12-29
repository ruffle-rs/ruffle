package {
    import flash.display.Sprite;

    // Tests methods of XML which add children: insertChildAfter,
    // insertChildBefore, prependChild, appendChild and replace.
    //
    // The first part varies the reference child (or the replaced property)
    // and always inserts the same new element. The second part varies the
    // inserted value. Every case uses a new document, and traces the document
    // together with whether the method returned the same XML.
    public class Test extends Sprite {
        private static const SOURCE:String = "<r x='1'><a/>text<b y='2'><c/></b><b>2</b><!--com--><?pi data?></r>";

        private var root_:XML;

        public function Test() {
            XML.prettyPrinting = false;
            XML.ignoreComments = false;
            XML.ignoreProcessingInstructions = false;

            var methods:Array = ["insertChildAfter", "insertChildBefore"];
            for each (var method:String in methods) {
                testReferences(method);
            }
            testReplacedProperties();
            for each (method in ["insertChildAfter", "insertChildBefore", "prependChild", "appendChild", "replace"]) {
                testValues(method);
                testReceivers(method);
            }
            testExistingNodes();
        }

        private function testReferences(method:String):void {
            trace("// " + method + ": reference child");
            var references:Array = [
                ["null", function():* { return null; }],
                ["undefined", function():* { return undefined; }],
                ["first child", function():* { return root_.a[0]; }],
                ["text child", function():* { return root_.children()[1]; }],
                ["last child", function():* { return root_.children()[5]; }],
                ["comment child", function():* { return root_.comments()[0]; }],
                ["grandchild", function():* { return root_.b[0].c[0]; }],
                ["attribute", function():* { return root_.@x[0]; }],
                ["the XML itself", function():* { return root_; }],
                ["copy of a child", function():* { return root_.a[0].copy(); }],
                ["list of one child", function():* { return root_.a; }],
                ["list of two children", function():* { return root_.b; }],
                ["empty list", function():* { return root_.missing; }],
                ["\"a\"", function():* { return "a"; }],
                ["0", function():* { return 0; }],
                ["QName", function():* { return new QName("a"); }],
                ["{}", function():* { return {}; }],
                ["Noisy", function():* { return new Noisy("a"); }]
            ];
            for each (var reference:Array in references) {
                run(reference[0], method, function():Array {
                    return [reference[1](), <new/>];
                });
            }
        }

        private function testReplacedProperties():void {
            trace("// replace: property");
            var properties:Array = [
                "a", "b", "missing", "*", "", "@x", "@missing", "0", "1", "5", "6", "7", "-1", "1.5", "01",
                "4294967295", 0, 5, 6, 1.5, -1, NaN, null, undefined, true, new QName("b"), new QName("", "b"),
                new QName("uri", "b"), new QName("uri", "*"), <a/>, {}, ["b"], new Noisy("b")
            ];
            for each (var property:* in properties) {
                run(describe(property), "replace", function():Array {
                    return [property, <new/>];
                });
            }
        }

        private function testValues(method:String):void {
            trace("// " + method + ": value");
            var values:Array = [
                null, undefined, "", "text", "<new/>", "a < b & c", 1.5, true, {}, [1, 2],
                new QName("uri", "name"), <new/>, <>text</>, <n1/> + <n2/>, <><n1/>text<n2/></>, new XMLList(),
                <e at="value"/>.@at, <e at="value"/>.@at[0], <!--new-->, <?new data?>,
                new Noisy("value")
            ];
            for each (var value:* in values) {
                run(describe(value), method, function():Array {
                    if (method == "insertChildAfter" || method == "insertChildBefore") {
                        return [root_.b[0], value];
                    } else if (method == "replace") {
                        return ["b", value];
                    } else {
                        return [value];
                    }
                });
            }
        }

        // Calls the method on XML other than an element
        private function testReceivers(method:String):void {
            trace("// " + method + ": receiver");
            var receivers:Array = [
                ["text", function():* { return root_.children()[1]; }],
                ["attribute", function():* { return root_.@x[0]; }],
                ["comment", function():* { return root_.comments()[0]; }],
                ["processing instruction", function():* { return root_.processingInstructions()[0]; }],
                ["list of one child", function():* { return root_.a; }],
                ["list of two children", function():* { return root_.b; }]
            ];
            for each (var receiver:Array in receivers) {
                run(receiver[0], method, function():Array {
                    if (method == "prependChild" || method == "appendChild") {
                        return [<new/>];
                    } else if (method == "replace") {
                        return ["*", <new/>];
                    } else {
                        return [null, <new/>];
                    }
                }, receiver[1]);
            }
        }

        // Inserts nodes which already belong to a document
        private function testExistingNodes():void {
            trace("// existing nodes");
            run("child after another child", "insertChildAfter", function():Array {
                return [root_.b[1], root_.a[0]];
            });
            run("child before itself", "insertChildBefore", function():Array {
                return [root_.a[0], root_.a[0]];
            });
            run("list of children", "prependChild", function():Array {
                return [root_.b];
            });
            run("all children", "appendChild", function():Array {
                return [root_.children()];
            });
            run("the XML itself", "appendChild", function():Array {
                return [root_];
            });
            run("the XML itself", "prependChild", function():Array {
                return [root_];
            });
            run("the XML itself", "replace", function():Array {
                return ["a", root_];
            });
            run("ancestor", "insertChildAfter", function():Array {
                return [null, root_];
            }, function():* { return root_.b[0]; });

            var other:XML = <other><child/></other>;
            var child:XML = other.child[0];
            run("child of other XML", "appendChild", function():Array {
                return [child];
            });
            trace("  other: " + other.toXMLString());
            trace("  parent changed: " + (child.parent() !== other));
            child.@added = "1";
            trace("  other: " + other.toXMLString());
            trace("  root: " + root_.toXMLString());
        }

        private function run(name:String, method:String, args:Function, receiver:Function = null):void {
            root_ = new XML(SOURCE);
            trace(method + ", " + name);
            try {
                var xml:* = receiver == null ? root_ : receiver();
                var result:* = call(xml, method, args());
                trace("  returned " + (result === xml ? "the same XML" : describe(result)));
            } catch (e:Error) {
                trace("  " + Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
            trace("  " + root_.toXMLString());
            trace("  length: " + root_.children().length());
        }

        // Uses static names, as xml[method] refers to children of the XML
        private function call(xml:*, method:String, args:Array):* {
            switch (method) {
                case "insertChildAfter": return xml.insertChildAfter(args[0], args[1]);
                case "insertChildBefore": return xml.insertChildBefore(args[0], args[1]);
                case "prependChild": return xml.prependChild(args[0]);
                case "appendChild": return xml.appendChild(args[0]);
                case "replace": return xml.replace(args[0], args[1]);
            }
        }

        private function describe(value:*):String {
            if (value is XML) {
                return "XML(" + value.nodeKind() + ")";
            } else if (value is XMLList) {
                return "XMLList(" + value.length() + ")";
            } else if (value is QName) {
                return "QName(" + value + ")";
            } else if (value is String) {
                return "\"" + value + "\"";
            } else if (value is Noisy) {
                return "Noisy";
            }
            return String(value);
        }
    }
}

class Noisy {
    private var name:String;

    public function Noisy(name:String) {
        this.name = name;
    }

    public function toString():String {
        trace("  toString called");
        return name;
    }

    public function valueOf():Object {
        trace("  valueOf called");
        return name;
    }
}
