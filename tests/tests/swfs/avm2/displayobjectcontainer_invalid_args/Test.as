package {
    import flash.display.DisplayObject;
    import flash.display.DisplayObjectContainer;
    import flash.display.Sprite;

    // Tests methods of DisplayObjectContainer that take child indices or
    // children with valid and invalid arguments.
    //
    // Methods taking indices are called on an empty container and on one with
    // three children ("a", "b" and "c"), with indices in and out of range and
    // with values that aren't integers. Methods taking children are called
    // with objects in every relation to the container: itself, its ancestors,
    // its children and descendants, unrelated objects, the stage and null.
    //
    // Calls that may change the children use freshly created objects. The
    // result (or the error) and the children after the call are traced.
    public class Test extends Sprite {
        private static const INDICES:Array = [
            0, 2, 3, 4, -1, 0x7FFFFFFF, -0x80000000, 0xFFFFFFFF, 0x100000001,
            1.9, -0.9, NaN, Infinity, null, undefined, "1", "foo"
        ];

        private static const RELATIONS:Array = [
            "null", "self", "parent", "grandparent", "stage", "child",
            "last child", "grandchild", "sibling", "orphan"
        ];

        public function Test() {
            testIndices();
            testIndexPairs();
            testChildren();
            testSwapChildren();
            testNames();
            trace("// Done");
        }

        private function testIndices():void {
            var index:*;
            for each (var count:int in [0, 3]) {
                for each (var method:String in ["getChildAt", "removeChildAt", "removeChildren"]) {
                    trace("// " + method + "(index), " + count + " children");
                    for each (index in INDICES) {
                        call(make(count), method, [index]);
                    }
                }

                trace("// addChildAt(new child, index), " + count + " children");
                for each (index in INDICES) {
                    call(make(count), "addChildAt", [named("new"), index]);
                }
            }

            var container:Sprite;
            for each (method in ["addChildAt", "setChildIndex"]) {
                trace("// " + method + "(existing child, index)");
                for each (index in INDICES) {
                    container = make(3);
                    call(container, method, [container.getChildAt(1), index]);
                }
            }
        }

        private function testIndexPairs():void {
            var indices:Array = [-1, 0, 1, 2, 3, 0x7FFFFFFF];
            for each (var method:String in ["swapChildrenAt", "removeChildren"]) {
                trace("// " + method + "(index, index), 3 children");
                for each (var first:int in indices) {
                    for each (var second:int in indices) {
                        call(make(3), method, [first, second]);
                    }
                }

                trace("// " + method + "(0, index), 0 children");
                for each (second in indices) {
                    call(make(0), method, [0, second]);
                }
            }
        }

        private function testChildren():void {
            var relation:String, container:Sprite;
            for each (var method:String in ["addChild", "contains", "getChildIndex", "removeChild"]) {
                trace("// " + method + "(child)");
                for each (relation in RELATIONS) {
                    container = makeTree();
                    call(container, method, [find(container, relation)]);
                }
            }

            for each (method in ["addChildAt", "setChildIndex"]) {
                for each (var index:int in [0, -1, 100]) {
                    trace("// " + method + "(child, " + index + ")");
                    for each (relation in RELATIONS) {
                        container = makeTree();
                        call(container, method, [find(container, relation), index]);
                    }
                }
            }

            trace("// called on the stage");
            for each (method in ["addChild", "contains", "getChildIndex", "removeChild"]) {
                call(stage, method, [stage]);
            }
        }

        private function testSwapChildren():void {
            trace("// swapChildren(child, child)");
            for each (var first:String in RELATIONS) {
                for each (var second:String in ["null", "child", "last child", "orphan"]) {
                    var container:Sprite = makeTree();
                    trace(first + ", " + second);
                    call(container, "swapChildren", [find(container, first), find(container, second)]);
                }
            }
        }

        private function testNames():void {
            trace("// getChildByName(name)");
            var container:Sprite = make(3);
            // The index traced at the end shows which "a" was returned.
            container.addChild(named("a"));
            container.addChild(named(""));
            container.addChild(named("5"));
            for each (var name:* in ["a", "A", "b", "", "missing", 5, null, undefined]) {
                call(container, "getChildByName", [name]);
            }
            trace("index of a: " + container.getChildIndex(container.getChildByName("a")));
        }

        private static function call(container:DisplayObjectContainer, method:String, args:Array):void {
            var label:String = method + "(" + args.map(describeElement).join(", ") + ")";
            try {
                var result:*;
                if (args.length == 1) {
                    result = container[method](args[0]);
                } else {
                    result = container[method](args[0], args[1]);
                }
                trace(label + " -> " + describe(result));
            } catch (e:Error) {
                trace(label + " -> " + Object(e).constructor);
                trace(e.getStackTrace());
            }
            if (container != container.stage) {
                trace("  children: " + children(container));
            }
        }

        // A container with up to three children, named "a", "b" and "c".
        private static function make(count:int):Sprite {
            var container:Sprite = named("container");
            for (var i:int = 0; i < count; i++) {
                container.addChild(named("abc".charAt(i)));
            }
            return container;
        }

        // A container with three children, the first of which has a child
        // ("grandchild"). The container and "sibling" are children of
        // "parent", which is a child of "grandparent". None of them are on
        // the stage.
        private static function makeTree():Sprite {
            var container:Sprite = make(3);
            Sprite(container.getChildAt(0)).addChild(named("grandchild"));
            var parent:Sprite = named("parent");
            parent.addChild(container);
            parent.addChild(named("sibling"));
            named("grandparent").addChild(parent);
            return container;
        }

        private function find(container:Sprite, relation:String):DisplayObject {
            switch (relation) {
                case "self": return container;
                case "parent": return container.parent;
                case "grandparent": return container.parent.parent;
                case "stage": return stage;
                case "child": return container.getChildAt(0);
                case "last child": return container.getChildAt(2);
                case "grandchild": return Sprite(container.getChildAt(0)).getChildAt(0);
                case "sibling": return container.parent.getChildAt(1);
                case "orphan": return named("orphan");
            }
            return null;
        }

        private static function named(name:String):Sprite {
            var sprite:Sprite = new Sprite();
            sprite.name = name;
            return sprite;
        }

        private static function children(container:DisplayObjectContainer):String {
            var names:Array = [];
            for (var i:int = 0; i < container.numChildren; i++) {
                names.push(container.getChildAt(i).name);
            }
            return names.join(" ");
        }

        private static function describeElement(value:*, index:int, array:Array):String {
            return describe(value);
        }

        private static function describe(value:*):String {
            if (value is DisplayObject) {
                return value == value.stage ? "[stage]" : "[" + value.name + "]";
            }
            return value is String ? "\"" + value + "\"" : String(value);
        }
    }
}
