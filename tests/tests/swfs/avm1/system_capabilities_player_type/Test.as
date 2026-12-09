package {
    import flash.display.Loader;
    import flash.display.Sprite;
    import flash.net.URLRequest;

    // Loads the AVM1 child that traces System.capabilities.playerType.
    // The AIR subtest needs an AVM2 root, so the AVM1 code lives in child.swf.
    public class Test extends Sprite {
        public function Test() {
            var loader:Loader = new Loader();
            addChild(loader);
            loader.load(new URLRequest("child.swf"));
        }
    }
}
