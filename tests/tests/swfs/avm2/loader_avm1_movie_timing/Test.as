package {
import flash.display.*;
import flash.events.*;
import flash.net.URLRequest;
import flash.system.fscommand;

// Traces only after a download completes: how many frames it takes differs between players.
public class Test extends Sprite {
    private var framesLeft:int = 0;
    private var loader:Loader;
    private var usedLoadBytes:Boolean = false;

    public function Test() {
        stage.addEventListener(Event.ENTER_FRAME, function(e:Event):void { log("stage enterFrame"); });
        stage.addEventListener(Event.FRAME_CONSTRUCTED, function(e:Event):void { log("stage frameConstructed"); });
        stage.addEventListener(Event.EXIT_FRAME, function(e:Event):void {
            log("stage exitFrame");
            if (framesLeft > 0 && --framesLeft == 0) next();
        });

        createLoader("load");
        loader.load(new URLRequest("loadee.swf"));
    }

    private function next():void {
        if (usedLoadBytes) {
            fscommand("quit");
            return;
        }

        usedLoadBytes = true;
        createLoader("loadBytes");
        loader.loadBytes(new LoadeeBytes());
    }

    private function log(s:String):void {
        if (framesLeft > 0) trace(s);
    }

    private function createLoader(method:String):void {
        loader = new Loader();
        addChild(loader);
        loader.addEventListener(Event.ADDED, function(e:Event):void {
            if (e.target != loader) log("added " + e.target);
        });

        var info:LoaderInfo = loader.contentLoaderInfo;
        info.addEventListener(ProgressEvent.PROGRESS, function(e:ProgressEvent):void {
            if (e.bytesLoaded != e.bytesTotal) return;

            trace("// " + method);
            framesLeft = 4;
        });
        info.addEventListener(Event.INIT, function(e:Event):void { log("init"); });
        info.addEventListener(Event.COMPLETE, function(e:Event):void { log("complete"); });
    }
}
}
