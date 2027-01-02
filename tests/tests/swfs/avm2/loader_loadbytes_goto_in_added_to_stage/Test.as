package {
import flash.display.*;
import flash.events.*;
import flash.system.fscommand;

public class Test extends Sprite {
    private var frame:int = 0;

    public function Test() {
        stage.addEventListener(Event.ENTER_FRAME, function(e:Event):void {
            frame++;
            trace("stage enterFrame");

            if (frame == 1) {
                load();
            } else if (frame == 4) {
                fscommand("quit");
            }
        });
        stage.addEventListener(Event.EXIT_FRAME, function(e:Event):void { trace("stage exitFrame"); });
    }

    private function load():void {
        var loader:Loader = new Loader();
        addChild(loader);

        var info:LoaderInfo = loader.contentLoaderInfo;
        info.addEventListener(Event.INIT, function(e:Event):void { trace("init"); });
        info.addEventListener(Event.COMPLETE, function(e:Event):void { trace("complete"); });

        loader.loadBytes(new LoadeeBytes());
    }
}
}
