package {
import flash.display.*;
import flash.events.*;
import flash.system.fscommand;

public class Test extends Sprite {
    private var a:Loader = mk("a"), b:Loader = mk("b");

    public function Test() {
        stage.addEventListener(Event.ENTER_FRAME, function(ev:Event):void {
            Log.frame++;
            Log.t("stage enterFrame");
            if (Log.frame == 1) {
                a.loadBytes(new LoadeeBytes());
                a.unload();
                a.loadBytes(new LoadeeYBytes());
                Log.t("a: Loadee, unload, LoadeeY: " + info(a));
            } else if (Log.frame == 3) {
                b.loadBytes(new LoadeeBytes());
                b.unload();
                b.loadBytes(new LoadeeYBytes());
                b.unload();
                Log.t("b: Loadee, unload, LoadeeY, unload: " + info(b));
            } else if (Log.frame == 5) {
                Log.t("a " + info(a));
                Log.t("b " + info(b));
                fscommand("quit");
            }
        });
        stage.addEventListener(Event.FRAME_CONSTRUCTED, function(ev:Event):void { Log.t("stage frameConstructed"); });
        stage.addEventListener(Event.EXIT_FRAME, function(ev:Event):void { Log.t("stage exitFrame"); });
    }

    private function mk(n:String):Loader {
        var l:Loader = new Loader();
        Log.names[l] = n;
        addChild(l);
        var i:LoaderInfo = l.contentLoaderInfo;
        i.addEventListener(Event.INIT, function(ev:Event):void { Log.t(n + " init content=" + l.content); });
        i.addEventListener(Event.COMPLETE, function(ev:Event):void { Log.t(n + " complete"); });
        i.addEventListener(Event.UNLOAD, function(ev:Event):void { Log.t(n + " unload"); });
        return l;
    }

    private static function info(l:Loader):String {
        return "numChildren=" + l.numChildren + " content=" + l.content;
    }
}
}
