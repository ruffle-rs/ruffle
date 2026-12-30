package {
    import flash.display.Sprite;
    import flash.external.ExternalInterface;

    public class Test extends Sprite {
        public function Test() {
            ExternalInterface.call("RuffleTest.com.example.test", new TestObject());
        }
    }
}

class TestObject {
    private var _testString:String = "hello world";

    public function get testString():String { return _testString; }

    public function get testNumber():Number { return 42; }
    public function get testBoolean():Boolean { return true; }
    public function get testNull():Object { return null; }
    public function get testNested():Object { return { label: "nested" }; }
    public function get testArray():Array { return ["array", 7, false]; }
}
