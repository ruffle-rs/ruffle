package {
    import flash.display.Sprite;

    // Traces Number.toString(radix) for edge cases of the digit loop:
    // values below 1, the 2^53 boundary, values whose digits fall outside the
    // radix, and the largest finite numbers.
    public class Test extends Sprite {
        public function Test() {
            var values:Array = [
                0.5, -0.5, -0, 0.99, -0.99, 1, -1, 1.5, -1.5,
                9007199254740992, 9007199254740994, -9007199254740994,
                139000000000000000, 1e20, 12345678901234567890,
                Number.MAX_VALUE, -Number.MAX_VALUE
            ];
            var radixes:Array = [2, 3, 16, 36];

            for each (var value:Number in values) {
                for each (var radix:int in radixes) {
                    trace(value + " (radix " + radix + "): " + value.toString(radix));
                }
            }
        }
    }
}
