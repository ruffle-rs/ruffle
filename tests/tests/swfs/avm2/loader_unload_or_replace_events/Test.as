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
    private var cases:Array;

    public function Test() {
        cases = [
            ["load, unload", function():void { loadFirst(); loader.unload(); }],
            ["load, unload in the last progress", function():void { onLastProgress(loader.unload); loadFirst(); }],
            ["loadBytes, unload, loadBytes", function():void { loadFirstBytes(); loader.unload(); loadFirstBytes(); }],
            ["loadBytes, unload, loadBytes, unload", function():void { loadFirstBytes(); loader.unload(); loadFirstBytes(); loader.unload(); }],
            ["loadBytes in the last progress", function():void { onLastProgress(loadFirstBytes); loadFirstBytes(); }],
            ["loadBytes in addedToStage", function():void { onAddedToStage = loadSecondBytes; loadFirstBytes(); }],
            ["loadBytes in init", function():void { once(loader.contentLoaderInfo, Event.INIT, loadSecondBytes); loadFirstBytes(); }],
            ["loadBytes in an image's init", function():void { once(loader.contentLoaderInfo, Event.INIT, loadSecondBytes); loadImageBytes(); }]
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
    private function loadSecondBytes(clip:MovieClip = null):void { trace("loading Second"); loader.loadBytes(new SecondBytes()); }
    private function loadImageBytes():void { loader.loadBytes(new ImageBytes()); }

    private function once(target:EventDispatcher, type:String, action:Function):void {
        target.addEventListener(type, function(e:Event):void {
            target.removeEventListener(type, arguments.callee);
            action();
        });
    }

    private function onLastProgress(action:Function):void {
        var done:Boolean = false;
        loader.contentLoaderInfo.addEventListener(ProgressEvent.PROGRESS, function(e:ProgressEvent):void {
            if (done || e.bytesLoaded != e.bytesTotal) return;

            done = true;
            action();
        });
    }
}
}
