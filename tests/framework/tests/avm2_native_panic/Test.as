package {
    import flash.display.Sprite;
    import flash.external.ExternalInterface;

    public class Test extends Sprite {
        public function Test() {
            ExternalInterface.call("panic");
        }
    }
}
