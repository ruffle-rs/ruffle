package {
import flash.display.*;
import flash.events.*;
import flash.net.URLRequest;
import flash.system.fscommand;

// Traces only after a download completes: how many frames it takes differs between players.
public class Test extends MovieClip {
    private var logging:Boolean = false;
    private var framesLogged:int = 0;
    private var a:Loader = new Loader();
    private var b:Loader = new Loader();
    private var bStarted:Boolean = false;
    private var gotoInEnterFrame:Boolean = false;

    public function Test() {
        var self:Test = this;
        addFrameScript(
            0, function():void { log("root frame 1 script"); stop(); },
            1, function():void { log("root frame 2 script"); stop(); },
            2, function():void { log("root frame 3 script"); stop(); },
            3, function():void { log("root frame 4 script"); stop(); });

        // Registered first, so it runs before the logging listener below.
        stage.addEventListener(Event.ENTER_FRAME, function(e:Event):void {
            if (gotoInEnterFrame) {
                gotoInEnterFrame = false;
                log("enterFrame handler: gotoAndStop(4)");
                self.gotoAndStop(4);
                log("enterFrame handler: gotoAndStop(4) returned");
            }
        });
        stage.addEventListener(Event.ENTER_FRAME, function(e:Event):void { frameEvent("enterFrame"); });
        stage.addEventListener(Event.FRAME_CONSTRUCTED, function(e:Event):void { frameEvent("frameConstructed"); });
        stage.addEventListener(Event.EXIT_FRAME, function(e:Event):void { frameEvent("exitFrame"); });

        addChild(a);
        addChild(b);

        logLoaderEvents("a", a, function():void { self.play(); });
        logLoaderEvents("b", b, function():void {
            log("progress handler: gotoAndStop(3)");
            self.gotoAndStop(3);
            log("progress handler: gotoAndStop(3) returned");
            gotoInEnterFrame = true;
        });
        a.load(new URLRequest("loadee.swf"));
    }

    private function log(s:String):void {
        if (logging) trace(s);
    }

    private function frameEvent(name:String):void {
        log("stage " + name + " (root currentFrame=" + currentFrame + ", a.numChildren=" + a.numChildren + ", b.numChildren=" + b.numChildren + ")");
        if (name == "exitFrame" && logging && ++framesLogged == 3) {
            logging = false;
            framesLogged = 0;
            if (!bStarted) {
                bStarted = true;
                b.load(new URLRequest("loadee.swf"));
            } else {
                fscommand("quit");
            }
        }
    }

    private function logLoaderEvents(n:String, l:Loader, onDownloaded:Function):void {
        var info:LoaderInfo = l.contentLoaderInfo;
        info.addEventListener(ProgressEvent.PROGRESS, function(e:ProgressEvent):void {
            if (e.bytesLoaded != e.bytesTotal) return;
            logging = true;
            log("");
            log(n + " progress " + e.bytesLoaded + "/" + e.bytesTotal);
            onDownloaded();
        });
        info.addEventListener(Event.INIT, function(e:Event):void { log(n + " init: content=" + l.content); });
        info.addEventListener(Event.COMPLETE, function(e:Event):void { log(n + " complete"); });
    }
}
}
