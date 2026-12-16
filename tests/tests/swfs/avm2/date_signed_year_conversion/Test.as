package {
    import flash.display.Sprite;

    public class Test extends Sprite {
        public function Test() {
            var maxTime:Number = new Date(2147483647, 0, 1).getTime();
            var overflowTime:Number = new Date(2147483648, 0, 1).getTime();

            trace("positive max: " + (maxTime > 0));
            trace("negative overflow: " + (overflowTime < 0));
            trace("parse control valid: " + !isNaN(Date.parse("Jan 1 2000 GMT")));
            trace("parse overflow rejected: " + isNaN(Date.parse("Jan 1 2147483648 GMT")));

            var largeDay:Date = new Date(2000, 0, 1e20);
            trace("large day UTC month: " + largeDay.getUTCMonth());
            trace("large day UTC date: " + largeDay.getUTCDate());
        }
    }
}
