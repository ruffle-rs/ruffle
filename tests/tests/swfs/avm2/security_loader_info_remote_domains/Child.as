package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.system.Security;

    public class Child extends Sprite {
        public function Child() {
            loaderInfo.sharedEvents.addEventListener("grant", function(event:Event):void {
                trace("child callback");
                Security.allowDomain("127.0.0.1");
            });
        }
    }
}
