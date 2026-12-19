package {
    import flash.display.Sprite;
    import flash.system.System;

    public class Test extends Sprite {
        public const results:Array = [];

        public function Test() {
            XML.ignoreComments = false;
            XML.ignoreProcessingInstructions = false;
            XML.prettyPrinting = false;
            report("available", "disposeXML" in System);

            var root:XML = new XML("<root><target id='outer'>text<child id='inner'><leaf>nested</leaf></child><!--comment--><?pi data?><![CDATA[cdata]]></target><sibling><keep/></sibling></root>");
            var target:XML = root.target[0];
            var child:XML = target.child[0];
            var leaf:XML = child.leaf[0];
            var nestedText:XML = leaf.children()[0];
            var targetAttribute:XML = target.@id[0];
            var childAttribute:XML = child.@id[0];
            var text:XML = target.children()[0];
            var comment:XML = target.children()[2];
            var instruction:XML = target.children()[3];
            var cdata:XML = target.children()[4];
            var sibling:XML = root.sibling[0];

            System.disposeXML(null);
            System.disposeXML(undefined);
            for each (var node:XML in [text, childAttribute, comment, instruction, cdata]) {
                System.disposeXML(node);
            }
            report("leaf parents", hasParent(text, target), hasParent(childAttribute, child),
                   hasParent(comment, target), hasParent(instruction, target), hasParent(cdata, target));

            System.disposeXML(target);
            report("target remains", hasParent(target, root), target.children().length(),
                   target.children()[0] === text, target.children()[1] === child,
                   target.children()[2] === comment, target.children()[3] === instruction,
                   target.children()[4] === cdata);
            report("direct parents", text.parent(), child.parent(), comment.parent(), instruction.parent(), cdata.parent());
            report("descendants", child.children().length(), leaf.children().length(),
                   leaf.parent(), nestedText.parent(), nestedText.toString());
            report("attributes", hasParent(targetAttribute, target), targetAttribute.toString(),
                   hasParent(childAttribute, child), childAttribute.toString());
            report("sibling remains", hasParent(sibling, root), sibling.toXMLString());
            report("serialized target", target.toXMLString());

            var next:XML = <next><initial/></next>;
            next.appendChild(child);
            child.appendChild(<newLeaf/>);
            var newLeaf:XML = child.newLeaf[0];
            report("reattached", target.children()[1] === child, next.children()[1] === child,
                   hasParent(child, next), hasParent(newLeaf, child));
            System.disposeXML(target);
            report("disposed again", target.children()[1] === child, next.children()[1] === child,
                   child.parent(), newLeaf.parent(), child.children().length());
        }

        private function hasParent(node:XML, parent:XML):Boolean {
            return node.parent() === parent;
        }

        private function report(...columns):void {
            var line:String = columns.map(function(value:*, ...unused):String {
                return String(value);
            }).join(" | ");
            results.push(line);
            trace(line);
        }
    }
}
