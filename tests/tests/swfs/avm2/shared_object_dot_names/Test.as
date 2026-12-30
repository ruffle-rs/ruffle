package {
    import flash.display.Sprite;
    import flash.net.SharedObject;

    public class Test extends Sprite {
        public function Test() {
            var names:Array = [
                "save", ".save", "..save", "...", "/.save",
                "dir/.save", "dir/..save", "x/y/.save",
                ".dir/save", "dir/.dir/save", "dir/..dir/save", "dir/.../save",
                "dir/../save", "dir/x/../save"
            ];

            for each (var name:String in names) {
                trace("\"" + name + "\": " + describe(name));
            }

            trace("Done");
        }

        private function describe(name:String):String {
            try {
                return SharedObject.getLocal(name) != null ? "ok" : "null";
            } catch (e:Error) {
                return Object(e).constructor + "\n" + e.getStackTrace();
            }
        }
    }
}
