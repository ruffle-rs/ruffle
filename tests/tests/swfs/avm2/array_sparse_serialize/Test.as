// NOTE: The p-code of this test was edited

package {
    import flash.display.MovieClip;
    import flash.utils.ByteArray;

    public class Test extends MovieClip {
        public function Test() {
            var sparseArray:Array = [];
            // 3_000_000_000
            sparseArray[3000000000] = "value";

            trace("Attempting to serialize the sparse array...");
            var byteArray:ByteArray = new ByteArray();
            byteArray.writeObject(sparseArray);

            trace("Raw contents of byte array:");
            for (var i = 0; i < byteArray.length; i ++) {
                trace("  " + i + ": " + byteArray[i]);
            }

            trace("Attempting to deserialize the sparse array...");
            byteArray.position = 0;
            var result:* = byteArray.readObject();
            trace("result: " + Object.prototype.toString.call(result));
            trace("result.length: " + result.length);
            trace("result[3000000000]: " + result[3000000000]);
        }
    }
}
