package {
import flash.display.*;
import flash.events.*;
import flash.system.fscommand;
import flash.utils.ByteArray;

public class Test extends Sprite {
    private var a:Loader = mk("a"), b:Loader = mk("b"), c:Loader = mk("c"), d:Loader = mk("d");

    public function Test() {
        stage.addEventListener(Event.ENTER_FRAME, function(ev:Event):void {
            Log.frame++;
            Log.t("stage enterFrame");
            if (Log.frame == 1) {
                a.loadBytes(new LoadeeBytes());
                a.unload();
                Log.t("a unloaded right after loadBytes: " + info(a));
            } else if (Log.frame == 3) {
                b.loadBytes(new LoadeeBytes());
            } else if (Log.frame == 4) {
                // Before b's first frame runs later in this frame.
                b.unload();
                Log.t("b unloaded in enterFrame: " + info(b));
            } else if (Log.frame == 5) {
                // The second load cancels the first one.
                c.loadBytes(new LoadeeBytes());
                c.loadBytes(new LoadeeYBytes());
                c.unload();
                Log.t("c loaded twice, then unloaded: " + info(c));
            } else if (Log.frame == 7) {
                var junk:ByteArray = new ByteArray();
                junk.writeUTFBytes("not a SWF");
                d.loadBytes(new LoadeeBytes());
                d.loadBytes(junk);
                Log.t("d loaded, then loaded junk: " + info(d));
            } else if (Log.frame == 9) {
                Log.t("a " + info(a));
                Log.t("b " + info(b));
                Log.t("c " + info(c));
                Log.t("d " + info(d));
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
        i.addEventListener(Event.INIT, function(ev:Event):void { Log.t(n + " init"); });
        i.addEventListener(Event.COMPLETE, function(ev:Event):void { Log.t(n + " complete"); });
        i.addEventListener(Event.UNLOAD, function(ev:Event):void { Log.t(n + " unload"); });
        // Ruffle doesn't give this error its ID (2124) yet.
        i.addEventListener(IOErrorEvent.IO_ERROR, function(ev:IOErrorEvent):void { Log.t(n + " ioError"); });
        return l;
    }

    private static function info(l:Loader):String {
        return "numChildren=" + l.numChildren + " content=" + l.content;
    }
}
}
