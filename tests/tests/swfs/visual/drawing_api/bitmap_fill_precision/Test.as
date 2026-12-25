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

    [SWF(width="240", height="380", backgroundColor="#202020")]
    public class Test extends MovieClip {
        // How far left and up of the stage each fill starts, in stage pixels.
        private static const DISTANCE:Number = 100000;

        // Texel size in stage pixels. It keeps texel edges at least 0.3 px away from pixel centers.
        private static const TEXEL:Number = 8.008;

        private var checkers:BitmapData = new BitmapData(256, 256, false, 0x3366CC);

        public function Test() {
            for (var y:int = 0; y < 256; y++) {
                for (var x:int = y % 2; x < 256; x += 2) {
                    checkers.setPixel(x, y, 0xF0C020);
                }
            }

            fill(5, 1, new Matrix(TEXEL, 0, 0, TEXEL));
            fill(50, 100, new Matrix(TEXEL / 100, 0, 0, TEXEL / 100));
            fill(95, 400, new Matrix(TEXEL / 400, 0, 0, TEXEL / 400));
            fill(140, 100, new Matrix(-TEXEL / 100, 0, 0, TEXEL / 100));
            fill(185, 100, new Matrix(0, TEXEL / 100, -TEXEL / 100, 0));
            fillObject(230, 100, new Matrix(0, TEXEL / 100, -TEXEL / 100, 0));
            stroke(275, 100, new Matrix(0, TEXEL / 100, -TEXEL / 100, 0));
        }

        private function addShape(y:Number, scale:Number):Graphics {
            var shape:Shape = new Shape();
            shape.x = -DISTANCE;
            shape.y = y - DISTANCE;
            shape.scaleX = scale;
            shape.scaleY = scale;
            addChild(shape);
            return shape.graphics;
        }

        private function fill(y:Number, scale:Number, matrix:Matrix):void {
            var g:Graphics = addShape(y, scale);
            g.beginBitmapFill(checkers, matrix);
            g.drawRect(DISTANCE / scale, DISTANCE / scale, 200 / scale, 40 / scale);
        }

        private function fillObject(y:Number, scale:Number, matrix:Matrix):void {
            var left:Number = DISTANCE / scale;
            var top:Number = DISTANCE / scale;
            var right:Number = left + 200 / scale;
            var bottom:Number = top + 40 / scale;

            var path:GraphicsPath = new GraphicsPath();
            path.moveTo(left, top);
            path.lineTo(right, top);
            path.lineTo(right, bottom);
            path.lineTo(left, bottom);
            addShape(y, scale).drawGraphicsData(new <IGraphicsData>[new GraphicsBitmapFill(checkers, matrix), path]);
        }

        private function stroke(y:Number, scale:Number, matrix:Matrix):void {
            var g:Graphics = addShape(y, scale);
            g.lineStyle(100 / scale, 0, 1, false, LineScaleMode.NORMAL, CapsStyle.NONE);
            g.lineBitmapStyle(checkers, matrix);
            g.moveTo(DISTANCE / scale, (DISTANCE + 50) / scale);
            g.lineTo((DISTANCE + 200) / scale, (DISTANCE + 50) / scale);
        }
    }
}
