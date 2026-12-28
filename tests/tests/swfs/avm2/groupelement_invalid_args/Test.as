package {
    import flash.display.Sprite;
    import flash.text.engine.ContentElement;
    import flash.text.engine.GraphicElement;
    import flash.text.engine.GroupElement;
    import flash.text.engine.TextBlock;
    import flash.text.engine.TextElement;

    // Tests methods of GroupElement with invalid indices and elements.
    //
    // Methods taking indices are called with indices in and out of range.
    // Methods taking elements are called with elements which are null, repeated,
    // used by another group or by a text block, or related to the group itself.
    //
    // Each call which may modify the group uses a new one with three text
    // elements. Its elements, and the group each of the involved elements
    // belongs to, are traced after the call.
    public class Test extends Sprite {
        private static const INDICES:Array = [-1, 0, 1, 2, 3, 4];

        // Kinds of vectors passed as new elements.
        private static const VECTORS:Array = [
            "null", "empty", "new", "two new", "graphic", "group", "[null]", "new and null",
            "same twice", "own first", "own second", "own last", "own all reversed", "from another group",
            "from a text block", "from itself", "custom class"
        ];

        private var group:GroupElement;
        private var other:GroupElement;
        private var block:TextBlock;

        public function Test() {
            testIndices();
            testElementIndex();
            testVectors();
            testReuse();
            testConstructor();
            trace("// Done");
        }

        private function testIndices():void {
            var index:*;
            trace("// getElementAt");
            for each (index in INDICES.concat(-0x80000000, 0x7FFFFFFF, 1.9, -0.9, NaN, null, "1", 0x100000001)) {
                createGroup();
                call("getElementAt", index);
            }

            trace("// replaceElements, no new elements");
            testPairs("null");
            trace("// replaceElements, new elements");
            testPairs("two new");

            trace("// splitTextElement");
            var split:int;
            for each (index in [0, 2]) {
                for each (split in [-1, 0, 1, 4, 5, 6]) {
                    createGroup();
                    call("splitTextElement", index, split);
                    traceState();
                }
            }
            for each (index in [-1, 3]) {
                createGroup();
                call("splitTextElement", index, 1);
                traceState();
            }

            trace("// splitTextElement, other kinds of elements");
            for each (var kind:String in ["graphic", "group"]) {
                createGroup();
                group.setElements(createVector(kind));
                call("splitTextElement", 0, 0);
                traceState();
            }
        }

        private function testPairs(kind:String):void {
            for each (var begin:int in INDICES) {
                for each (var end:int in INDICES) {
                    if (begin > end) {
                        // Reversed ranges are skipped on purpose, as they
                        // aren't safe to execute.
                        continue;
                    }
                    createGroup();
                    call("replaceElements", begin, end, createVector(kind));
                    traceState();
                }
            }
        }

        private function testElementIndex():void {
            trace("// getElementIndex");
            createGroup();
            for each (var element:ContentElement in [
                group.getElementAt(0), group.getElementAt(2), group, other.getElementAt(0), null
            ]) {
                call("getElementIndex", element);
            }
        }

        private function testVectors():void {
            for each (var method:String in ["setElements", "replaceElements"]) {
                for each (var kind:String in VECTORS) {
                    trace("// " + method + ", " + kind);
                    createGroup();
                    var vector:Vector.<ContentElement> = createVector(kind);
                    if (method == "setElements") {
                        call(method, vector);
                    } else {
                        call(method, 1, 2, vector);
                    }
                    traceState();
                    for each (var element:ContentElement in vector) {
                        trace("passed " + describe(element) + " belongs to " + describe(parentOf(element)));
                    }
                }
            }
        }

        private function testReuse():void {
            trace("// removed elements");
            createGroup();
            var removed:Vector.<ContentElement> = group.replaceElements(0, 2, null);
            trace("fixed: " + removed.fixed);
            for each (var element:ContentElement in removed) {
                trace(describe(element) + " belongs to " + describe(parentOf(element)));
            }
            call("replaceElements", 0, 0, removed);
            traceState();

            trace("// modifying the vector afterwards");
            createGroup();
            var vector:Vector.<ContentElement> = createVector("two new");
            group.setElements(vector);
            vector.pop();
            traceState();
        }

        private function testConstructor():void {
            for each (var kind:String in VECTORS) {
                if (kind == "from itself") {
                    // The new group can't be passed to its own constructor.
                    continue;
                }
                trace("// constructor, " + kind);
                createGroup();
                try {
                    group = new GroupElement(createVector(kind));
                    trace("created");
                } catch (e:Error) {
                    trace(Object(e).constructor);
                    trace(e.getStackTrace());
                }
                traceState();
            }
        }

        private function createGroup():void {
            group = new GroupElement(new <ContentElement>[
                new TextElement("aaaaa"), new TextElement("bbbbb"), new TextElement("ccccc")
            ]);
            other = new GroupElement(new <ContentElement>[new TextElement("other text")]);
            block = new TextBlock(new TextElement("block text"));
        }

        private function createVector(kind:String):Vector.<ContentElement> {
            var element:ContentElement = new TextElement("new1");
            switch (kind) {
                case "null": return null;
                case "empty": return new <ContentElement>[];
                case "new": return new <ContentElement>[element];
                case "two new": return new <ContentElement>[element, new TextElement("new2")];
                case "graphic": return new <ContentElement>[new GraphicElement(new Sprite(), 10, 10)];
                case "group": return new <ContentElement>[new GroupElement(new <ContentElement>[element])];
                case "[null]": return new <ContentElement>[null];
                case "new and null": return new <ContentElement>[element, null];
                case "same twice": return new <ContentElement>[element, element];
                case "own first": return new <ContentElement>[group.getElementAt(0)];
                case "own second": return new <ContentElement>[group.getElementAt(1)];
                case "own last": return new <ContentElement>[group.getElementAt(2)];
                case "own all reversed":
                    return new <ContentElement>[
                        group.getElementAt(2), group.getElementAt(1), group.getElementAt(0)
                    ];
                case "from another group": return new <ContentElement>[other.getElementAt(0)];
                case "from a text block": return new <ContentElement>[block.content];
                case "from itself": return new <ContentElement>[group];
                case "custom class": return new <ContentElement>[new CustomElement()];
            }
            return null;
        }

        private function call(method:String, ...args):void {
            var names:Array = [];
            for each (var arg:* in args) {
                names.push(describe(arg));
            }
            var label:String = method + "(" + names.join(", ") + ")";
            try {
                var result:*;
                switch (args.length) {
                    case 1: result = group[method](args[0]); break;
                    case 2: result = group[method](args[0], args[1]); break;
                    default: result = group[method](args[0], args[1], args[2]); break;
                }
                trace(label + " -> " + describe(result));
            } catch (e:Error) {
                trace(label + " -> " + Object(e).constructor);
                trace(e.getStackTrace());
            }
        }

        private function traceState():void {
            trace("  group: " + elementsOf(group) + ", other: " + elementsOf(other)
                    + ", block: " + describe(block.content));
        }

        private function elementsOf(parent:GroupElement):String {
            var result:Array = [];
            for (var i:int = 0; i < parent.elementCount; i++) {
                var element:ContentElement = parent.getElementAt(i);
                var correct:Boolean = element == null || element.groupElement == parent;
                result.push(describe(element) + (correct ? "" : " of " + describe(element.groupElement)));
            }
            return "[" + result.join(", ") + "]";
        }

        private function parentOf(element:ContentElement):* {
            return element == null ? null : element.groupElement;
        }

        private function describe(value:*):String {
            if (value is Vector.<ContentElement>) {
                var result:Array = [];
                for each (var element:ContentElement in value) {
                    result.push(describe(element));
                }
                return "Vector[" + result.join(", ") + "]";
            }
            if (value === group) {
                return "group";
            }
            if (value === other) {
                return "other";
            }
            if (value is GraphicElement) {
                return "graphic";
            }
            if (value is GroupElement) {
                return "GroupElement" + elementsOf(value);
            }
            if (value is TextElement) {
                return value.text;
            }
            return value is String ? "\"" + value + "\"" : String(value);
        }
    }
}

import flash.text.engine.ContentElement;

class CustomElement extends ContentElement {
}
