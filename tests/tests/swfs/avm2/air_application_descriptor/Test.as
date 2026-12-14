package {
    import flash.desktop.NativeApplication;
    import flash.display.Sprite;

    // NativeApplication reads the ID and the descriptor of the application
    // from its application.xml.
    public class Test extends Sprite {
        public function Test() {
            var app:NativeApplication = NativeApplication.nativeApplication;
            trace("applicationID: " + app.applicationID);

            var descriptor:XML = app.applicationDescriptor;
            var ns:Namespace = descriptor.namespace();
            trace("namespace: " + ns.uri);
            trace("root: " + descriptor.localName());
            trace("id: " + descriptor.ns::id);
            trace("versionNumber: " + descriptor.ns::versionNumber);
            trace("versionLabel: " + descriptor.ns::versionLabel);
            trace("name: " + descriptor.ns::name);
            trace("content: " + descriptor.ns::initialWindow.ns::content);

            // Each call gives the same XML object, and changing it doesn't
            // change applicationID.
            trace("same object: " + (app.applicationDescriptor === descriptor));
            descriptor.ns::versionNumber = "9.9.9";
            descriptor.ns::id = "changed";
            trace("versionNumber after a change: " + app.applicationDescriptor.ns::versionNumber);
            trace("applicationID after a change: " + app.applicationID);
        }
    }
}
