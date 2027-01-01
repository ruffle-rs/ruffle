package {
    import flash.display.Sprite;

    // Enumerates arrays whose length is the maximum of 4294967295, with a
    // dynamic property, with and without an element, so that the dynamic
    // property can't be numbered after the elements in a 32-bit index.
    public class Test extends Sprite {
        public function Test() {
            var withElement:Array = [];
            withElement.length = 4294967295;
            withElement[0] = "x";
            withElement.foo = "y";
            dump("element at 0, length 4294967295", withElement);

            var onlyProperty:Array = [];
            onlyProperty.length = 4294967295;
            onlyProperty.foo = "y";
            dump("no elements, length 4294967295", onlyProperty);

            trace("Done");
        }

        private function dump(name:String, array:Array):void {
            var keys:Array = [];

            for (var key:* in array) {
                keys.push(key);
            }

            trace(name + ": " + keys.join(","));
        }
    }
}
