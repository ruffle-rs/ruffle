package {
    import flash.display.CapsStyle;
    import flash.display.GraphicsPath;
    import flash.display.GraphicsSolidFill;
    import flash.display.GraphicsStroke;
    import flash.display.IGraphicsData;
    import flash.display.LineScaleMode;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.display.StageQuality;

    public class Test extends Sprite {
        public function Test() {
            drawStrokes();

            // The height of a horizontal line shows how thick its stroke is.
            for each (var thickness:Number in [0, 0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3.5, 4.5, 4.51, 10.2, 254.5, 255, 300, -1]) {
                var shape:Shape = new Shape();
                shape.graphics.lineStyle(thickness);
                shape.graphics.moveTo(10, 10);
                shape.graphics.lineTo(50, 10);
                trace("thickness " + thickness + ": height " + shape.height);

                shape = new Shape();
                var stroke:GraphicsStroke = new GraphicsStroke(thickness);
                stroke.fill = new GraphicsSolidFill(0);
                var path:GraphicsPath = new GraphicsPath();
                path.moveTo(10, 10);
                path.lineTo(50, 10);
                shape.graphics.drawGraphicsData(new <IGraphicsData>[stroke, path]);
                trace("GraphicsStroke with thickness " + thickness + ": height " + shape.height);
            }
        }

        // Strokes of some thicknesses, drawn four times as large and without smoothing so
        // that their edges fall on whole pixels: `lineStyle` on the left, `GraphicsStroke`
        // on the right. Thicknesses that round to 0 are left out: those are hairlines,
        // which are always a pixel wide.
        private function drawStrokes():void {
            stage.quality = StageQuality.LOW;

            var strokes:Sprite = new Sprite();
            strokes.scaleX = strokes.scaleY = 4;
            addChild(strokes);

            var y:Number = 3;
            for each (var thickness:Number in [0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3.5, 4.5, 4.51, 10.2]) {
                y += Math.ceil(thickness / 2);

                var shape:Shape = new Shape();
                shape.graphics.lineStyle(thickness, 0, 1, false, LineScaleMode.NORMAL, CapsStyle.NONE);
                shape.graphics.moveTo(5, y);
                shape.graphics.lineTo(45, y);
                strokes.addChild(shape);

                shape = new Shape();
                var stroke:GraphicsStroke = new GraphicsStroke(thickness, false, LineScaleMode.NORMAL, CapsStyle.NONE);
                stroke.fill = new GraphicsSolidFill(0);
                var path:GraphicsPath = new GraphicsPath();
                path.moveTo(55, y);
                path.lineTo(95, y);
                shape.graphics.drawGraphicsData(new <IGraphicsData>[stroke, path]);
                strokes.addChild(shape);

                y += Math.ceil(thickness / 2) + 3;
            }
        }
    }
}
