package flash.display {
    [API("662")]
    public final class GraphicsPath implements IGraphicsPath, IGraphicsData {
        [Ruffle(NativeAccessible)]
        public var commands:Vector.<int>;

        [Ruffle(NativeAccessible)]
        public var data:Vector.<Number>;

        [Ruffle(NativeAccessible)]
        private var _winding:String;

        public function GraphicsPath(
            commands:Vector.<int> = null,
            data:Vector.<Number> = null,
            winding:String = "evenOdd"
        ) {
            this.commands = commands;
            this.data = data;

            if (winding != GraphicsPathWinding.EVEN_ODD && winding != GraphicsPathWinding.NON_ZERO) {
                Error.throwError(ArgumentError, 2008, "winding");
            }
            this._winding = winding;
        }

        public function get winding():String {
            return this._winding;
        }

        public function set winding(value:String):void {
            if (value != GraphicsPathWinding.EVEN_ODD && value != GraphicsPathWinding.NON_ZERO) {
                Error.throwError(ArgumentError, 2008, "winding");
            } else {
                this._winding = value;
            }
        }

        [API("674")] // The online docs say 694, but that's a lie. This is the correct number from playerglobal.swc.
        public function cubicCurveTo(
            controlX1:Number,
            controlY1:Number,
            controlX2:Number,
            controlY2:Number,
            anchorX:Number,
            anchorY:Number
        ):void {
            if (commands == null) {
                commands = new Vector.<int>();
            }
            if (data == null) {
                data = new Vector.<Number>();
            }
            commands.AS3::push(GraphicsPathCommand.CUBIC_CURVE_TO);
            data.AS3::push(controlX1, controlY1, controlX2, controlY2, anchorX, anchorY);
        }

        public function curveTo(controlX:Number, controlY:Number, anchorX:Number, anchorY:Number):void {
            if (commands == null) {
                commands = new Vector.<int>();
            }
            if (data == null) {
                data = new Vector.<Number>();
            }
            commands.AS3::push(GraphicsPathCommand.CURVE_TO);
            data.AS3::push(controlX, controlY, anchorX, anchorY);
        }

        public function lineTo(x:Number, y:Number):void {
            if (commands == null) {
                commands = new Vector.<int>();
            }
            if (data == null) {
                data = new Vector.<Number>();
            }
            commands.AS3::push(GraphicsPathCommand.LINE_TO);
            data.AS3::push(x, y);
        }

        public function moveTo(x:Number, y:Number):void {
            if (commands == null) {
                commands = new Vector.<int>();
            }
            if (data == null) {
                data = new Vector.<Number>();
            }
            commands.AS3::push(GraphicsPathCommand.MOVE_TO);
            data.AS3::push(x, y);
        }

        public function wideLineTo(x:Number, y:Number):void {
            if (commands == null) {
                commands = new Vector.<int>();
            }
            if (data == null) {
                data = new Vector.<Number>();
            }
            // "Wide" variant seems to literally just exist to use the same amount of data values as curveTo
            // The first two values are arbitrary. When consuming, they are ignored.
            // https://help.adobe.com/en_US/FlashPlatform/reference/actionscript/3/flash/display/GraphicsPathCommand.html#WIDE_LINE_TO
            commands.AS3::push(GraphicsPathCommand.WIDE_LINE_TO);
            data.AS3::push(0, 0, x, y);
        }

        public function wideMoveTo(x:Number, y:Number):void {
            if (commands == null) {
                commands = new Vector.<int>();
            }
            if (data == null) {
                data = new Vector.<Number>();
            }
            // "Wide" variant seems to literally just exist to use the same amount of data values as curveTo
            // The first two values are arbitrary. When consuming, they are ignored.
            // https://help.adobe.com/en_US/FlashPlatform/reference/actionscript/3/flash/display/GraphicsPathCommand.html#WIDE_MOVE_TO
            commands.AS3::push(GraphicsPathCommand.WIDE_MOVE_TO);
            data.AS3::push(0, 0, x, y);
        }
    }
}
