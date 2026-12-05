package {
    import flash.display.Sprite;

    public class Test extends Sprite {
        public function Test() {
            probe("short", [Array.NUMERIC]);
            probe("long", [Array.NUMERIC, Array.DESCENDING, Array.NUMERIC]);
            probe("equal", [Array.NUMERIC, Array.DESCENDING]);
            probe("scalar", Array.NUMERIC);
            var option:Object = { valueOf: function():int { trace("option coerced"); return Array.NUMERIC; } };
            probe("ignored coercion", [option]);
        }

        private function probe(label:String, options:*):void {
            var items:Array = [
                {id:"A", first:"2", second:"1"},
                {id:"B", first:"10", second:"2"},
                {id:"C", first:"2", second:"2"}
            ];
            var result:Array = items.sortOn(["first", "second"], options);
            trace(label + ": " + result[0].id + "," + result[1].id + "," + result[2].id);
        }
    }
}
