package {
    import flash.display.BitmapData;
    import flash.display.CapsStyle;
    import flash.display.Graphics;
    import flash.display.GraphicsBitmapFill;
    import flash.display.GraphicsPath;
    import flash.display.IGraphicsData;
    import flash.display.LineScaleMode;
    import flash.display.MovieClip;
    import flash.display.Shape;
    import flash.geom.Matrix;

    [SWF(width="200", height="200", backgroundColor="#202020")]
    public class Test extends MovieClip {
        public function Test() {
            var checkers:BitmapData = new BitmapData(2, 2, false, 0x3366CC);
            checkers.setPixel(0, 0, 0xF0C020);
            checkers.setPixel(1, 1, 0xF0C020);

            // 4000 px is 80000 twips, and 16.16 fixed point stops at 32768.
            var matrix:Matrix = new Matrix(4000, 0, 0, 4000);

            var g:Graphics = cell(10, 10, 0.01);
            g.beginBitmapFill(checkers, matrix);
            g.drawRect(0, 0, 8000, 8000);

            var path:GraphicsPath = new GraphicsPath();
            path.moveTo(0, 0);
            path.lineTo(8000, 0);
            path.lineTo(8000, 8000);
            path.lineTo(0, 8000);
            cell(110, 10, 0.01).drawGraphicsData(new <IGraphicsData>[new GraphicsBitmapFill(checkers, matrix), path]);

            // Line thickness is limited to 255, so this shape is scaled up more than the fills.
            g = cell(10 - 360, 150 - 400, 0.1);
            g.lineStyle(240, 0, 1, false, LineScaleMode.NORMAL, CapsStyle.NONE);
            g.lineBitmapStyle(checkers, matrix);
            g.moveTo(3600, 4000);
            g.lineTo(4400, 4000);

            g = cell(110, 110, 0.01);
            g.beginBitmapFill(checkers, new Matrix(0, 4000, -4000, 0));
            g.drawRect(0, 0, 8000, 8000);
        }

        private function cell(x:Number, y:Number, scale:Number):Graphics {
            var shape:Shape = new Shape();
            shape.x = x;
            shape.y = y;
            shape.scaleX = scale;
            shape.scaleY = scale;
            addChild(shape);
            return shape.graphics;
        }
    }
}
