package {
    import flash.display.Sprite;

    [SWF(width="200", height="200", backgroundColor="#101010")]
    public class Test extends Sprite {
        public function Test() {
            // The maskee and the mask sit 2e8 px apart, and each draws its rect back near the origin.
            // The coordinates are multiples of 8 px, which float32 holds exactly at this distance.
            var maskee:Sprite = new Sprite();
            maskee.x = -100000000;
            maskee.graphics.beginFill(0xFF0000);
            maskee.graphics.drawRect(100000032, 32, 160, 160);
            addChild(maskee);

            var mask:Sprite = new Sprite();
            mask.x = 100000000;
            mask.graphics.beginFill(0x0000FF);
            mask.graphics.drawRect(-99999936, 64, 96, 96);
            addChild(mask);

            maskee.mask = mask;
        }
    }
}
