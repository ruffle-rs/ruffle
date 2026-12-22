package {
    import flash.display.Sprite;

    // Tests assigning to XMLLists. Assigns to an index of lists created in
    // different ways (they differ in what ECMA-357 calls [[TargetObject]]
    // and [[TargetProperty]]), with every combination of the index (an
    // existing item or the length) and the kind of value. Primitives other
    // than strings and indices past the length are tested separately on
    // every list. Then assigns to named properties and attributes of lists
    // of different lengths. Each case starts with a fresh document.
    public class Test extends Sprite {
        private static const SOURCE:String = '<root a="1"><item>A</item>text<item b="2">B</item><!--c--><?pi d?><other/></root>';

        private static const LISTS:Array = [
            ["x.item", function(x:XML):XMLList { return x.item; }],
            ["x.missing", function(x:XML):XMLList { return x.missing; }],
            ["x.other", function(x:XML):XMLList { return x.other; }],
            ["x.@a", function(x:XML):XMLList { return x.@a; }],
            ["x.@missing", function(x:XML):XMLList { return x.@missing; }],
            ["x.*", function(x:XML):XMLList { return x.*; }],
            ["x.children()", function(x:XML):XMLList { return x.children(); }],
            ["x.text()", function(x:XML):XMLList { return x.text(); }],
            ["x.comments()", function(x:XML):XMLList { return x.comments(); }],
            ["x.item.@b", function(x:XML):XMLList { return x.item.@b; }],
            ["x.other.sub", function(x:XML):XMLList { return x.other.sub; }],
            ["x.item.sub", function(x:XML):XMLList { return x.item.sub; }],
            ["x.missing.sub", function(x:XML):XMLList { return x.missing.sub; }],
            ["x..item", function(x:XML):XMLList { return x..item; }],
            ["new XMLList()", function(x:XML):XMLList { return new XMLList(); }],
            ["XMLList(x.item)", function(x:XML):XMLList { return XMLList(x.item); }],
            ["x.item + x.other", function(x:XML):XMLList { return x.item + x.other; }]
        ];

        private static const PRIMITIVES:Array = [
            ["number", function():* { return 5; }],
            ["null", function():* { return null; }],
            ["undefined", function():* { return undefined; }]
        ];

        private static const VALUES:Array = [
            ["string", function():* { return "s"; }],
            ["element", function():* { return <new n="3">N</new>; }],
            ["element with parent", function():* { return <p><new>N</new></p>.children()[0]; }],
            ["text node", function():* { return <p>T</p>.children()[0]; }],
            ["attribute", function():* { return <p n="V"/>.@n[0]; }],
            ["comment", function():* { return XML("<p><!--C--></p>").comments()[0]; }],
            ["empty list", function():* { return new XMLList(); }],
            ["list of 1", function():* { return <p><new>N</new></p>.children(); }],
            ["list of 2", function():* { return <p><n1/><n2/></p>.children(); }],
            ["list of 1 text", function():* { return <p>T</p>.text(); }],
            ["list of 1 attribute", function():* { return <p n="V"/>.@n; }]
        ];

        public function Test() {
            XML.prettyPrinting = false;
            XML.ignoreComments = false;
            XML.ignoreProcessingInstructions = false;

            var list:Array, value:Array;

            trace("// list[index] = value");
            for each (list in LISTS) {
                for each (var index:String in ["0", "length"]) {
                    for each (value in VALUES) {
                        put(list, index, value);
                    }
                }
            }

            trace("// list[index] = primitive");
            for each (list in LISTS) {
                for each (index in ["0", "length"]) {
                    for each (value in PRIMITIVES) {
                        put(list, index, value);
                    }
                }
            }

            trace("// list[length + 1] = value");
            for each (list in LISTS) {
                put(list, "length + 1", VALUES[0]);
            }

            trace("// list.name = value, list.@name = value, list.* = value");
            for each (list in LISTS) {
                for each (var name:String in ["item", "fresh", "@a", "@fresh", "*"]) {
                    for each (value in [VALUES[0], VALUES[1], VALUES[8]]) {
                        putName(list, name, value);
                    }
                }
            }
        }

        private static function put(list:Array, index:String, value:Array):void {
            var x:XML = new XML(SOURCE);
            var l:XMLList = list[1](x);
            var i:int = index == "0" ? 0 : index == "length" ? l.length() : l.length() + 1;
            trace(list[0] + "[" + index + "] = " + value[0]);
            try {
                l[i] = value[1]();
            } catch (e:Error) {
                trace("  " + Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
            trace("  list: " + describe(l));
            trace("  x:    " + x.toXMLString());
        }

        private static function putName(list:Array, name:String, value:Array):void {
            var x:XML = new XML(SOURCE);
            var l:XMLList = list[1](x);
            trace(list[0] + "." + name + " = " + value[0] + " (length " + l.length() + ")");
            try {
                if (name.charAt(0) == "@") {
                    l.@[name.substr(1)] = value[1]();
                } else if (name == "*") {
                    l.* = value[1]();
                } else {
                    l[name] = value[1]();
                }
            } catch (e:Error) {
                trace("  " + Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
            trace("  list: " + describe(l));
            trace("  x:    " + x.toXMLString());
        }

        private static function describe(l:XMLList):String {
            var parts:Array = [];
            for (var i:int = 0; i < l.length(); i++) {
                var item:XML = l[i];
                parts.push(item.nodeKind() + " " + item.toXMLString() + (item.parent() === undefined ? " (no parent)" : ""));
            }
            return l.length() + " [" + parts.join(", ") + "]";
        }
    }
}
