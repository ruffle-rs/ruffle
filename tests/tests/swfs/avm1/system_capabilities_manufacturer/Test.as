package {
    import flash.display.Loader;
    import flash.display.Sprite;
    import flash.net.URLRequest;

    // Loads an AVM1 SWF 8, which reads the vendor.
    public class Test extends Sprite {
        public function Test() {
            var loader:Loader = new Loader();
            loader.load(new URLRequest("loaded.swf8.swf"));
            addChild(loader);
        }
    }
}
