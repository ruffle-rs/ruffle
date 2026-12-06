// AIR twin of Test.as: the same checks, but the lines are written to a file,
// since trace() output doesn't reach anywhere when AIR runs in Wine. This is
// how output.txt was recorded, with AIR SDK 51.1.4.1 for Windows:
//
//   amxmlc -swf-version=44 -output TestAir.swf TestAir.as
//   echo -n "Z:/absolute/path/to/output.txt" > result.path
//   wine adl64.exe -runtime "Z:<sdk>/runtimes/air/win64" TestAir.xml .
package {
    import flash.desktop.NativeApplication;
    import flash.display.Sprite;
    import flash.filesystem.File;
    import flash.filesystem.FileMode;
    import flash.filesystem.FileStream;

    public class TestAir extends Sprite {
        private var out:String = "";

        private function log(s:String):void {
            out += s + "\n";
        }

        public function TestAir() {
            var app:NativeApplication = NativeApplication.nativeApplication;

            log("applicationID: " + app.applicationID);
            log("publisherID: " + app.publisherID);

            var descriptor:XML = app.applicationDescriptor;
            var air:Namespace = descriptor.namespace();
            log("same object: " + (descriptor === app.applicationDescriptor));
            log("namespace: " + air.uri);
            log(descriptor.toXMLString());

            descriptor.air::id = "rs.ruffle.test.changed";
            log("id after change: " + app.applicationDescriptor.air::id);
            log("applicationID after change: " + app.applicationID);

            var p:File = File.applicationDirectory.resolvePath("result.path");
            var ps:FileStream = new FileStream();
            ps.open(p, FileMode.READ);
            var target:String = ps.readUTFBytes(ps.bytesAvailable).replace(/\s+$/, "");
            ps.close();
            var s:FileStream = new FileStream();
            s.open(new File(target), FileMode.WRITE);
            s.writeUTFBytes(out);
            s.close();
            app.exit();
        }
    }
}
