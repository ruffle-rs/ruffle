package
{
    import flash.display.GraphicsPath;
    import flash.display.GraphicsSolidFill;
    import flash.display.GraphicsStroke;
    import flash.display.IGraphicsData;
    import flash.display.MovieClip;
    import flash.display.Shape;
    
    [SWF(width="15", height="15")]
    public class Test extends MovieClip
    {
        private var curX:uint = 0;
        private var curY:uint = 0;
        private function nextPos() {
            curX += 5;
            if (curX == 15) {
                curX = 0;
                curY += 5;
            }
            if (curY == 15) {
                throw new Error();
            }
        }
        public function Test()
        {
            var bg = new Shape();
            bg.graphics.beginFill(0x00FFFF, 1);
            bg.graphics.drawRect(0, 0, 15, 15);
            addChild(bg);

            // beginFill(0xFFFFFFFF) should not generate any fill, as in FP
            var invisible = new Shape();
            invisible.graphics.beginFill(0xFFFFFFFF, 1);
            invisible.graphics.drawRect(curX, curY, 5, 5);
            addChild(invisible);
            // The fill should be completely non-existent, not just invisible
            trace(invisible.hitTestPoint(curX + 2, curY + 2, true)); // false
            nextPos();

            // Any other color should be visible
            var white = new Shape();
            white.graphics.beginFill(0xFFFFFFFE, 1);
            white.graphics.drawRect(curX, curY, 5, 5);
            addChild(white);
            trace(white.hitTestPoint(curX + 2, curY + 2, true)); // true
            nextPos();

            // Including with different alphas
            var white = new Shape();
            white.graphics.beginFill(0xFFFFFFFE, 0.5);
            white.graphics.drawRect(curX, curY, 5, 5);
            addChild(white);
            trace(white.hitTestPoint(curX + 2, curY + 2, true)); // true
            nextPos();

            // beginFill(0xFFFFFFFF) should still cancel any previous fills
            var invisible2 = new Shape();
            invisible2.graphics.beginFill(0xFFFF00, 1);
            invisible2.graphics.beginFill(0xFFFFFFFF, 1);
            invisible2.graphics.drawRect(curX, curY, 5, 5);
            addChild(invisible2);
            trace(invisible2.hitTestPoint(curX + 2, curY + 2, true)); // false
            nextPos();

            // The same should apply to GraphicsSolidFill
            var invisible3 = new Shape();
            invisible3.graphics.drawGraphicsData(new <IGraphicsData>[
                new GraphicsSolidFill(0xFFFFFFFF, 1)
            ]);
            invisible3.graphics.drawRect(curX, curY, 5, 5);
            addChild(invisible3);
            trace(invisible3.hitTestPoint(curX + 2, curY + 2, true)); // false
            nextPos();

            // But *NOT* when it's inside a GraphicsStroke
            var stroke = new GraphicsStroke();
            stroke.thickness = 2;
            stroke.fill = new GraphicsSolidFill(0xFFFFFFFF, 0.5);
            var path = new GraphicsPath();
            path.moveTo(curX, curY + 2);
            path.lineTo(curX + 5, curY + 2);
            var notInvisible = new Shape();
            notInvisible.graphics.drawGraphicsData(new <IGraphicsData>[
                stroke,
                path
            ]);
            addChild(notInvisible);
            trace(notInvisible.hitTestPoint(curX + 2, curY + 2, true)); // true
            nextPos();
            
            // Any other color in a GraphicsSolidFill should be visible
            var white2 = new Shape();
            white2.graphics.drawGraphicsData(new <IGraphicsData>[
                new GraphicsSolidFill(0xFFFFFFFE, 1)
            ]);
            white2.graphics.drawRect(curX, curY, 5, 5);
            addChild(white2);
            trace(white2.hitTestPoint(curX + 2, curY + 2, true)); // true
        }
    }
}


