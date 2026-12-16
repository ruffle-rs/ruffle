package {
    import flash.display.Sprite;

    public class Test extends Sprite {
        public function Test() {
            var maxTime:Number = new Date(2147483647, 0, 1).getTime();
            var overflowTime:Number = new Date(2147483648, 0, 1).getTime();

            trace("date24772 positive max: " + (maxTime > 0));
            trace("date24772 negative overflow: " + (overflowTime < 0));
            trace("date24772 parse control valid: " + !isNaN(Date.parse("Jan 1 2000 GMT")));
            trace("date24772 parse overflow rejected: " + isNaN(Date.parse("Jan 1 2147483648 GMT")));
        }
    }
}
