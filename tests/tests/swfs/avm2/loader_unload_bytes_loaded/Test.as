package {
import flash.display.*;
import flash.events.*;
import flash.system.fscommand;

public class Test extends Sprite {
    private var loader:Loader = new Loader();
    private var frame:int = 0;

    public function Test() {
        addChild(loader);
        stage.addEventListener(Event.ENTER_FRAME, function(e:Event):void {
            frame++;
            if (frame == 1) {
                loader.loadBytes(new LoadeeBytes());
                loader.unload();
                trace("after unload: " + info());
            } else if (frame == 3) {
                trace("later: " + info());
                fscommand("quit");
            }
        });
    }

    private function info():String {
        var i:LoaderInfo = loader.contentLoaderInfo;
        return "numChildren=" + loader.numChildren + " bytesLoaded=" + i.bytesLoaded + " bytesTotal=" + i.bytesTotal;
    }
}
}
