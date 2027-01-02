package {
import flash.display.*;
import flash.events.*;
import flash.net.URLRequest;
import flash.system.fscommand;
import flash.utils.ByteArray;

public class Test extends Sprite {
    private static const FRAMES_PER_CASE:int = 5;

    // Called by first.swf.
    public static var onConstructor:Function;
    public static var onAddedToStage:Function;

    private var frame:int = 0;
    private var loader:Loader;
    private var otherLoader:Loader;
    private var cases:Array;

    public function Test() {
        cases = [
            ["load, unload in the enterFrame after the download", function():void { onLastProgress(unloadInNextEnterFrame); loadFirst(); }],
            ["loadBytes, unload", function():void { loadFirstBytes(); loader.unload(); }],
            ["loadBytes, unload in the next enterFrame", function():void { loadFirstBytes(); unloadInNextEnterFrame(); }],
            ["loadBytes, unload, goto in the constructor", function():void { onConstructor = gotoFrame2; loadFirstBytes(); loader.unload(); }],
            ["loadBytes, unload, goto in addedToStage", function():void { onAddedToStage = gotoFrame2; loadFirstBytes(); loader.unload(); }],
            ["load, load", function():void { loadFirst(); loadSecond(); }],
            ["load, loadBytes", function():void { loadFirst(); loadSecondBytes(); }],
            ["loadBytes, load", function():void { loadFirstBytes(); loadSecond(); }],
            ["load, unload, load", function():void { loadFirst(); loader.unload(); loadSecond(); }],
            ["loadBytes, loadBytes, unload", function():void { loadFirstBytes(); loadSecondBytes(); loader.unload(); }],
            ["loadBytes, loadBytes with junk", function():void { loadFirstBytes(); loadJunk(); }],
            ["loadBytes in the first progress", function():void { once(loader.contentLoaderInfo, ProgressEvent.PROGRESS, loadSecondBytes); loadFirstBytes(); }],
            ["loadBytes in the constructor", function():void { onConstructor = loadSecondBytes; loadFirstBytes(); }],
            ["loadBytes in complete", function():void { once(loader.contentLoaderInfo, Event.COMPLETE, loadSecondBytes); loadFirstBytes(); }],
            ["loadBytes in an image's complete", function():void { once(loader.contentLoaderInfo, Event.COMPLETE, loadSecondBytes); loadImageBytes(); }],
            ["loadBytes in ioError", function():void { once(loader.contentLoaderInfo, IOErrorEvent.IO_ERROR, loadSecondBytes); loadJunk(); }],
            ["two Loaders", function():void { otherLoader = createLoader(); otherLoader.loadBytes(new FirstBytes()); loadFirstBytes(); }]
        ];

        stage.addEventListener(Event.ENTER_FRAME, function(e:Event):void {
            if (frame % FRAMES_PER_CASE == 0) {
                if (loader) finishCase();

                if (cases.length == 0) {
                    fscommand("quit");
                    return;
                }

                startCase(cases.shift());
            }

            frame++;
        });
    }

    private function startCase(testCase:Array):void {
        trace("// " + testCase[0]);
        onConstructor = onAddedToStage = function(clip:MovieClip):void {};
        loader = createLoader();
        testCase[1]();
    }

    private function finishCase():void {
        trace("numChildren=" + loader.numChildren + " content=" + loader.content);

        if (otherLoader) {
            trace("other numChildren=" + otherLoader.numChildren + " content=" + otherLoader.content);
            removeChild(otherLoader);
            otherLoader = null;
        }

        removeChild(loader);
        loader = null;
        trace("");
    }

    private function createLoader():Loader {
        var newLoader:Loader = new Loader();
        addChild(newLoader);

        var info:LoaderInfo = newLoader.contentLoaderInfo;
        info.addEventListener(Event.INIT, function(e:Event):void { trace("init: content=" + newLoader.content); });
        info.addEventListener(Event.COMPLETE, function(e:Event):void { trace("complete: content=" + newLoader.content); });
        info.addEventListener(Event.UNLOAD, function(e:Event):void { trace("unload"); });
        info.addEventListener(IOErrorEvent.IO_ERROR, function(e:Event):void { trace("ioError"); });

        return newLoader;
    }

    private function loadFirst():void { loader.load(new URLRequest("first.swf")); }
    private function loadFirstBytes():void { loader.loadBytes(new FirstBytes()); }
    private function loadSecond():void { loader.load(new URLRequest("second.swf")); }
    private function loadSecondBytes(clip:MovieClip = null):void { trace("loading Second"); loader.loadBytes(new SecondBytes()); }
    private function loadImageBytes():void { loader.loadBytes(new ImageBytes()); }

    private function gotoFrame2(clip:MovieClip):void {
        trace("gotoAndStop(2)");
        clip.gotoAndStop(2);
        trace("gotoAndStop(2) returned");
    }

    private function loadJunk():void {
        var bytes:ByteArray = new ByteArray();
        bytes.writeUTFBytes("not a SWF");
        loader.loadBytes(bytes);
    }

    private function unloadInNextEnterFrame():void { once(stage, Event.ENTER_FRAME, loader.unload); }

    private function onLastProgress(action:Function):void {
        var done:Boolean = false;
        loader.contentLoaderInfo.addEventListener(ProgressEvent.PROGRESS, function(e:ProgressEvent):void {
            if (done || e.bytesLoaded != e.bytesTotal) return;

            done = true;
            action();
        });
    }

    private function once(target:EventDispatcher, type:String, action:Function):void {
        target.addEventListener(type, function(e:Event):void {
            target.removeEventListener(type, arguments.callee);
            action();
        });
    }
}
}
