// NOTE: The p-code of this test was edited

package {
    import flash.display.MovieClip;

    public class Test extends MovieClip {
        public function Test() {
            var key:* = undefined;
            var value:* = undefined;

            var sparseArray:Array = [];
            // 3_000_000_000
            sparseArray[3000000000] = "value";

            // NOTE: This loop is manually edited in
            for (var (enumerationIndex, key, value) in sparseArray) {
                trace("enumeration index: " + enumerationIndex);
                trace("nextname result: " + key);
                trace("nextvalue result: " + value);
            }
        }
    }
}
