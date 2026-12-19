package {
    import flash.display.Sprite;
    import flash.system.System;

    public class Test extends Sprite {
        public function Test() {
            // Disposing null should be a no-op
            System.disposeXML(null);
            trace("dispose null: ok");

            // Dispose a child element
            var doc:XML = <root a="1"><child b="2"><grandchild>hello</grandchild></child><sibling/></root>;
            var child:XML = doc.child[0];
            var grandchild:XML = child.grandchild[0];
            System.disposeXML(child);

            trace("after disposing child:");
            trace("doc children: " + doc.children().length());
            trace("child parent: " + child.parent());
            trace("child children: " + child.children().length());
            trace("child attrs: " + child.attributes().length());
            trace("grandchild parent: " + grandchild.parent());

            // Dispose an attribute
            var attr:XML = doc.@a[0];
            System.disposeXML(attr);
            trace("after disposing attr:");
            trace("doc attrs: " + doc.attributes().length());
            trace("attr parent: " + attr.parent());

            // Dispose root
            var sibling:XML = doc.sibling[0];
            System.disposeXML(doc);
            trace("after disposing root:");
            trace("doc children: " + doc.children().length());
            trace("sibling parent: " + sibling.parent());
        }
    }
}
