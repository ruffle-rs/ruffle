package {
    import flash.display.CapsStyle;
    import flash.display.Graphics;
    import flash.display.JointStyle;
    import flash.display.LineScaleMode;
    import flash.display.MovieClip;
    import flash.display.Shape;

    [SWF(width="330", height="120", backgroundColor="#202020")]
    public class Test extends MovieClip {
        public function Test() {
            // Three line styles, none of them ending the fill.
            var g:Graphics = cell(0);
            g.beginFill(0x3366CC);
            line(g, 0xE04020);
            g.moveTo(10, 10);
            g.lineTo(90, 10);
            line(g, 0x40A060);
            g.lineTo(90, 90);
            line(g, 0xF0C020);
            g.lineTo(10, 90);

            // A line style turned off while the fill is open.
            g = cell(1);
            g.beginFill(0x3366CC);
            line(g, 0xE04020);
            g.moveTo(10, 10);
            g.lineTo(90, 10);
            g.lineStyle();
            g.lineTo(90, 90);
            g.lineTo(10, 90);

            // A line style changed after the path is back where the fill started.
            g = cell(2);
            g.beginFill(0x3366CC);
            line(g, 0xE04020);
            g.moveTo(10, 10);
            g.lineTo(90, 10);
            g.lineTo(90, 90);
            g.lineTo(10, 10);
            line(g, 0x40A060);
            g.lineTo(10, 90);
        }

        private function cell(column:int):Graphics {
            var shape:Shape = new Shape();
            shape.x = 10 + column * 105;
            shape.y = 10;
            addChild(shape);
            return shape.graphics;
        }

        private static function line(g:Graphics, color:uint):void {
            g.lineStyle(4, color, 1, false, LineScaleMode.NORMAL, CapsStyle.NONE, JointStyle.MITER);
        }
    }
}
