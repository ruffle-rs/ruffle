package {
import flash.display.*;
import flash.events.*;
import flash.net.URLRequest;
import flash.system.fscommand;

public class Test extends Sprite {
    private var a:Loader = new Loader();

    public function Test() {
        Log.names[a] = "a";
        addChild(a);
        var i:LoaderInfo = a.contentLoaderInfo;
        i.addEventListener(ProgressEvent.PROGRESS, function(ev:ProgressEvent):void {
            if (ev.bytesLoaded == ev.bytesTotal) {
                Log.t("a progress 100%");
                a.unload();
                Log.t("a unloaded: " + info());
            }
        });
        i.addEventListener(Event.INIT, function(ev:Event):void { Log.t("a init"); });
        i.addEventListener(Event.COMPLETE, function(ev:Event):void { Log.t("a complete"); });
        i.addEventListener(Event.UNLOAD, function(ev:Event):void { Log.t("a unload"); });
        stage.addEventListener(Event.ENTER_FRAME, function(ev:Event):void {
            // Ruffle's test runner delivers the file a frame earlier than Flash Player does,
            // so this test logs which events fire, not when.
            Log.frame++;
            if (Log.frame == 5) {
                Log.t("a " + info());
                fscommand("quit");
            }
        });
        a.load(new URLRequest("loadee.swf"));
    }

    private function info():String {
        return "numChildren=" + a.numChildren + " content=" + a.content;
    }
}
}
