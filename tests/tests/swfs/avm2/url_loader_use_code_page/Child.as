package {
    import flash.display.Sprite;
    import flash.system.System;

    public class Child extends Sprite {
        public function Child() {
            trace("AVM2 child", System.useCodePage);
            System.useCodePage = false;
        }
    }
}
