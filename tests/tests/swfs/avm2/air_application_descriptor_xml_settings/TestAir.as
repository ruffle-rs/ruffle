// AIR twin of Test.as: the same checks, but the lines are written to a file,
// since trace() output doesn't reach anywhere when AIR runs in Wine. This is
// how output.txt was recorded, with AIR SDK 51.1.4.1 for Windows:
//
//   amxmlc -swf-version=44 -output TestAir.swf TestAir.as
//   echo -n "Z:/absolute/path/to/output.txt" > result.path
//   wine adl64.exe -runtime "Z:<sdk>/runtimes/air/win64" TestAir.xml .
//
// Checks that NativeApplication.applicationDescriptor isn't affected by the
// XML settings when it's read for the first time: it has no comments,
// processing instructions or whitespace text nodes. Also checks the
// publisherID of a descriptor without a <publisherID>.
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

            log("publisherID: " + app.publisherID);

            XML.ignoreComments = false;
            XML.ignoreProcessingInstructions = false;
            XML.ignoreWhitespace = false;

            var descriptor:XML = app.applicationDescriptor;
            log("ignoreComments: " + XML.ignoreComments);
            log("ignoreProcessingInstructions: " + XML.ignoreProcessingInstructions);
            log("ignoreWhitespace: " + XML.ignoreWhitespace);

            var kinds:Array = [];
            for each (var child:XML in descriptor.children()) {
                kinds.push(child.nodeKind());
            }
            log("children: " + kinds.join(", "));
            log(descriptor.toXMLString());

            XML.setSettings(XML.defaultSettings());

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
