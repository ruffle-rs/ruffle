package {
    import flash.display.GradientType;
    import flash.display.Graphics;
    import flash.display.JointStyle;
    import flash.display.LineScaleMode;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.geom.Matrix;
    import flash.geom.Rectangle;

    [SWF(width="470", height="300", backgroundColor="#202020")]
    public class Test extends Sprite {
        public function Test() {
            // Top: no grid at 1x and 2x, a grid at 2x, the same rotated.
            add(panel(new Sprite()), 10, 10, 1, 1);
            add(panel(new Sprite()), 80, 10, 2, 2);
            add(gridded(panel(new Sprite())), 210, 10, 2, 2);
            add(gridded(panel(new Sprite())), 460, 10, 2, 2).rotation = 90;

            // Bottom: wide, tall, shrunk, a scaled child.
            add(gridded(panel(new Sprite())), 10, 140, 4, 1);
            add(gridded(panel(new Sprite())), 260, 140, 1, 2.5);
            add(gridded(panel(new Sprite())), 330, 140, 0.5, 0.5);

            var parent:Sprite = new Sprite();
            var child:Shape = new Shape();
            panel(child, 2);
            child.scaleX = child.scaleY = 0.5;
            parent.addChild(child);
            add(gridded(parent), 330, 180, 2, 1.5);
        }

        private function add(sprite:Sprite, x:Number, y:Number, scaleX:Number, scaleY:Number):Sprite {
            sprite.x = x;
            sprite.y = y;
            sprite.scaleX = scaleX;
            sprite.scaleY = scaleY;
            addChild(sprite);
            return sprite;
        }

        private static function gridded(sprite:Sprite):Sprite {
            sprite.scale9Grid = new Rectangle(20, 20, 20, 20);
            return sprite;
        }

        // Draws the panel `scale` times larger than 60x60.
        private static function panel(target:*, scale:Number = 1):* {
            var g:Graphics = target.graphics;
            // Body.
            var body:Matrix = new Matrix();
            body.createGradientBox(60 * scale, 60 * scale);
            g.beginGradientFill(GradientType.LINEAR, [0xE8EEF4, 0x8098B0], [1, 1], [0, 255], body);
            g.drawRect(0, 0, 60 * scale, 60 * scale);
            g.endFill();
            // Title bar.
            g.beginFill(0x3060C0);
            g.drawRect(0, 0, 60 * scale, 14 * scale);
            g.endFill();
            // Corner marks.
            g.beginFill(0xE04020);
            g.drawRect(4 * scale, 50 * scale, 6 * scale, 6 * scale);
            g.drawRect(50 * scale, 50 * scale, 6 * scale, 6 * scale);
            g.endFill();
            // A one pixel border just inside the edge.
            g.lineStyle(scale, 0x101820, 1, false, LineScaleMode.NORMAL, null, JointStyle.MITER);
            g.drawRect(0.5 * scale, 0.5 * scale, 59 * scale, 59 * scale);
            return target;
        }
    }
}
