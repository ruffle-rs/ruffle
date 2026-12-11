package {
    import flash.display.Loader;
    import flash.display.Sprite;
    import flash.net.URLRequest;

    public class Test extends Sprite {
        public function Test() {
            var loader:Loader = new Loader();
            addChild(loader);
            loader.load(new URLRequest("http://127.0.0.1:18081/loader-info-domains/parent.swf"));
        }
    }
}
