package {
import flash.display.*;
import flash.events.*;
import flash.system.fscommand;

public class Test extends Sprite {
    private var loader:Loader = new Loader();
    private var frame:int = 0;

    public function Test() {
        close("before any load");
        loader.loadBytes(new LoadeeBytes());
        close("right after loadBytes");
        stage.addEventListener(Event.ENTER_FRAME, function(e:Event):void {
            frame++;
            if (frame == 3) {
                close("after loadBytes finished");
                fscommand("quit");
            }
        });
    }

    private function close(when:String):void {
        try {
            loader.close();
            trace(when + ": no error");
        } catch (e:Error) {
            trace(when + ": " + e);
        }
    }
}
}
