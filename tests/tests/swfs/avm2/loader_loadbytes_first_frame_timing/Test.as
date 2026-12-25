package {
import flash.display.*;
import flash.events.*;
import flash.system.fscommand;
import flash.utils.ByteArray;
import flash.utils.Timer;

public class Test extends Sprite {
    private var frame:int = 0;
    // Nothing is logged meanwhile: how many frames the timer takes varies.
    private var waitingForTimer:Boolean = false;

    public function Test() {
        var self:Test = this;
        stage.addEventListener(Event.ENTER_FRAME, function(e:Event):void {
            if (waitingForTimer) return;

            frame++;
            trace("stage enterFrame " + frame);
            if (frame == 2) {
                load("b", new LoadeeBytes());
            } else if (frame == 4) {
                load("chain", new ChainBytes());
            } else if (frame == 7) {
                waitingForTimer = true;
                var timer:Timer = new Timer(1, 1);
                timer.addEventListener(TimerEvent.TIMER, function(te:TimerEvent):void {
                    waitingForTimer = false;
                    trace("timer");
                    self.load("d", new LoadeeBytes());
                });
                timer.start();
            } else if (frame == 10) {
                fscommand("quit");
            }
        });
        stage.addEventListener(Event.FRAME_CONSTRUCTED, function(e:Event):void { if (!waitingForTimer) trace("stage frameConstructed"); });
        stage.addEventListener(Event.EXIT_FRAME, function(e:Event):void { if (!waitingForTimer) trace("stage exitFrame"); });
        load("a", new LoadeeBytes());
    }

    public function load(name:String, bytes:ByteArray):void {
        var loader:Loader = new Loader();
        addChild(loader);
        loader.contentLoaderInfo.addEventListener(Event.INIT, function(e:Event):void { trace(name + " init"); });
        loader.contentLoaderInfo.addEventListener(Event.COMPLETE, function(e:Event):void { trace(name + " complete"); });
        loader.loadBytes(bytes);
        trace(name + " loadBytes returned: numChildren=" + loader.numChildren);
    }
}
}
