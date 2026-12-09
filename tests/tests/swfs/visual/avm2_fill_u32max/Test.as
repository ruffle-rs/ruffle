package
{
    import flash.display.GraphicsPath;
    import flash.display.GraphicsSolidFill;
    import flash.display.GraphicsStroke;
    import flash.display.IGraphicsData;
    import flash.display.MovieClip;
    import flash.display.Shape;
    
    [SWF(width="25", height="25")]
    public class Test extends MovieClip
    {
        private var curX:int = 0;
        private var curY:int = 0;

        private function runTest(testFunc) {
            function runOne(func) {
                if (curY == 25) throw new Error();
                func();
                curX += 5;
                if (curX == 25) {
                    curX = 0;
                    curY += 5;
                }
            }

            runOne(function() { testFunc(1.0); });
            runOne(function() { testFunc(0.5); });
            runOne(function() { testFunc(0.0); });
        }

        public function Test()
        {
            var bg = new Shape();
            bg.graphics.beginFill(0x00FFFF, 1);
            bg.graphics.drawRect(0, 0, 25, 25);
            addChild(bg);

            trace("// beginFill(0xFFFFFFFF)");
            runTest(function(alpha) {
                var shape = new Shape();
                shape.graphics.beginFill(0xFFFFFFFF, alpha);
                shape.graphics.drawRect(curX, curY, 5, 5);
                addChild(shape);
                trace(shape.hitTestPoint(curX + 2, curY + 2, true));
            });

            trace("// beginFill(0xFFFFFFFE)");
            runTest(function(alpha) {
                var shape = new Shape();
                shape.graphics.beginFill(0xFFFFFFFE, alpha);
                shape.graphics.drawRect(curX, curY, 5, 5);
                addChild(shape);
                trace(shape.hitTestPoint(curX + 2, curY + 2, true));
            });

            trace("// beginFill(0xFFFFFFFF) overwriting previous fill color");
            runTest(function(alpha) {
                var shape = new Shape();
                shape.graphics.beginFill(0xFFFF00, 1);
                shape.graphics.beginFill(0xFFFFFFFF, alpha);
                shape.graphics.drawRect(curX, curY, 5, 5);
                addChild(shape);
                trace(shape.hitTestPoint(curX + 2, curY + 2, true));
            });

            trace("// GraphicsSolidFill(0xFFFFFFFF) in drawGraphicsData()");
            runTest(function(alpha) {
                var shape = new Shape();
                shape.graphics.drawGraphicsData(new <IGraphicsData>[
                    new GraphicsSolidFill(0xFFFFFFFF, alpha)
                ]);
                shape.graphics.drawRect(curX, curY, 5, 5);
                addChild(shape);
                trace(shape.hitTestPoint(curX + 2, curY + 2, true));
            });
            
            trace("// GraphicsSolidFill(0xFFFFFFFE) in drawGraphicsData()");
            runTest(function(alpha) {
                var shape = new Shape();
                shape.graphics.drawGraphicsData(new <IGraphicsData>[
                    new GraphicsSolidFill(0xFFFFFFFE, alpha)
                ]);
                shape.graphics.drawRect(curX, curY, 5, 5);
                addChild(shape);
                trace(shape.hitTestPoint(curX + 2, curY + 2, true));
            });

            trace("// GraphicsSolidFill(0xFFFFFFFF) in GraphicsStroke.fill");
            runTest(function(alpha) {
                var stroke = new GraphicsStroke();
                stroke.thickness = 2;
                stroke.fill = new GraphicsSolidFill(0xFFFFFFFF, alpha);
                var path = new GraphicsPath();
                path.moveTo(curX, curY + 2);
                path.lineTo(curX + 5, curY + 2);
                var shape = new Shape();
                shape.graphics.drawGraphicsData(new <IGraphicsData>[
                    stroke,
                    path
                ]);
                addChild(shape);
                trace(shape.hitTestPoint(curX + 2, curY + 2, true));
            });

            trace("// GraphicsSolidFill(0xFFFFFFFE) in GraphicsStroke.fill");
            runTest(function(alpha) {
                var stroke = new GraphicsStroke();
                stroke.thickness = 2;
                stroke.fill = new GraphicsSolidFill(0xFFFFFFFE, alpha);
                var path = new GraphicsPath();
                path.moveTo(curX, curY + 2);
                path.lineTo(curX + 5, curY + 2);
                var shape = new Shape();
                shape.graphics.drawGraphicsData(new <IGraphicsData>[
                    stroke,
                    path
                ]);
                addChild(shape);
                trace(shape.hitTestPoint(curX + 2, curY + 2, true));
            });
        }
    }
}


