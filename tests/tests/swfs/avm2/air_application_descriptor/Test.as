// Checks what NativeApplication reports for the application descriptor in
// application.xml: the application and publisher IDs, and the descriptor XML.
package {
    import flash.desktop.NativeApplication;
    import flash.display.Sprite;

    public class Test extends Sprite {
        public function Test() {
            var app:NativeApplication = NativeApplication.nativeApplication;

            trace("applicationID: " + app.applicationID);
            trace("publisherID: " + app.publisherID);

            var descriptor:XML = app.applicationDescriptor;
            var air:Namespace = descriptor.namespace();
            trace("same object: " + (descriptor === app.applicationDescriptor));
            trace("namespace: " + air.uri);
            trace(descriptor.toXMLString());

            descriptor.air::id = "rs.ruffle.test.changed";
            trace("id after change: " + app.applicationDescriptor.air::id);
            trace("applicationID after change: " + app.applicationID);
        }
    }
}
