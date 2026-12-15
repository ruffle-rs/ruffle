package {
    import flash.display.MovieClip;
    import flash.display.Sprite;
    import flash.geom.Rectangle;

    public class Test extends MovieClip {
        public function Test() {
            trySetGrid("rotated", null, 0);
            trySetGrid("rotated, then rotationX 10", "rotationX", 10);
            trySetGrid("rotated, then rotationY 10", "rotationY", 10);
            trySetGrid("rotated, then rotationZ 30", "rotationZ", 30);
            trySetGrid("rotated, then scaleZ 2", "scaleZ", 2);
            trySetGrid("rotated, then rotationX 0", "rotationX", 0);
            trySetGrid("rotated, then scaleZ 1", "scaleZ", 1);
        }

        private static function trySetGrid(name:String, property:String, value:Number):void {
            var target:Sprite = new Sprite();
            target.graphics.beginFill(0x3366CC);
            target.graphics.drawRect(0, 0, 60, 60);
            target.rotation = 30;
            if (property != null) {
                target[property] = value;
            }
            try {
                target.scale9Grid = new Rectangle(20, 20, 20, 20);
                trace(name + ": " + target.scale9Grid);
            } catch (e:Error) {
                trace(name + ": " + e.name + " " + e.errorID + ", kept " + target.scale9Grid);
            }
        }
    }
}
