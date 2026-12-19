package {
import flash.display.MovieClip;
import flash.events.Event;
import flash.utils.getDefinitionByName;
import flash.utils.getQualifiedClassName;
public class Loadee extends MovieClip {
    private static const Log:Object = getDefinitionByName("Log");
    private var n:String;
    public function Loadee() {
        n = getQualifiedClassName(this) + " of " + Log.names[loaderInfo.loader];
        Log.t(n + " ctor parent=" + parent + " cf=" + currentFrame);
        addFrameScript(0, function():void { Log.t(n + " fs1"); stop(); });
        addEventListener(Event.ADDED_TO_STAGE, function(e:Event):void { Log.t(n + " addedToStage"); });
        addEventListener(Event.REMOVED_FROM_STAGE, function(e:Event):void { Log.t(n + " removedFromStage"); });
    }
}
}
