package {
import flash.utils.Dictionary;
public class Log {
    public static var frame:int = 0;
    public static var names:Dictionary = new Dictionary(true);
    public static function t(s:String):void { trace("f" + frame + " " + s); }
}
}
