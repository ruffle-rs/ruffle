// Checks that NativeApplication.applicationDescriptor isn't affected by the
// XML settings when it's read for the first time: it has no comments,
// processing instructions or whitespace text nodes. Also checks the
// publisherID of a descriptor without a <publisherID>.
package {
    import flash.desktop.NativeApplication;
    import flash.display.Sprite;

    public class Test extends Sprite {
        public function Test() {
            var app:NativeApplication = NativeApplication.nativeApplication;

            trace("publisherID: " + app.publisherID);

            XML.ignoreComments = false;
            XML.ignoreProcessingInstructions = false;
            XML.ignoreWhitespace = false;

            var descriptor:XML = app.applicationDescriptor;
            trace("ignoreComments: " + XML.ignoreComments);
            trace("ignoreProcessingInstructions: " + XML.ignoreProcessingInstructions);
            trace("ignoreWhitespace: " + XML.ignoreWhitespace);

            var kinds:Array = [];
            for each (var child:XML in descriptor.children()) {
                kinds.push(child.nodeKind());
            }
            trace("children: " + kinds.join(", "));
            trace(descriptor.toXMLString());

            XML.setSettings(XML.defaultSettings());
        }
    }
}
