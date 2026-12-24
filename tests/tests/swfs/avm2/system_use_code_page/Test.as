package {
    import flash.display.Sprite;
    import flash.system.System;

    public class Test extends Sprite {
        public function Test() {
            trace(System.useCodePage);
            trace(typeof System.useCodePage);

            System.useCodePage = true;
            trace(System.useCodePage);

            System.useCodePage = false;
            trace(System.useCodePage);

            var dynamicSystem:Object = System;
            dynamicSystem.useCodePage = "non-empty string";
            trace(System.useCodePage);
            trace(typeof System.useCodePage);

            dynamicSystem.useCodePage = 1;
            trace(System.useCodePage);

            dynamicSystem.useCodePage = 0;
            trace(System.useCodePage);

            dynamicSystem.useCodePage = "";
            trace(System.useCodePage);

            dynamicSystem.useCodePage = undefined;
            trace(System.useCodePage);

            dynamicSystem.useCodePage = {};
            trace(System.useCodePage);
        }
    }
}
