package flash.display {
    [API("662")]
    public final class GraphicsStroke implements IGraphicsStroke, IGraphicsData {
        [Ruffle(NativeAccessible)]
        private var _caps:String;

        [Ruffle(NativeAccessible)]
        public var fill:IGraphicsFill;

        [Ruffle(NativeAccessible)]
        private var _joints:String;

        [Ruffle(NativeAccessible)]
        public var miterLimit:Number;

        [Ruffle(NativeAccessible)]
        public var pixelHinting:Boolean;

        [Ruffle(NativeAccessible)]
        private var _scaleMode:String;

        [Ruffle(NativeAccessible)]
        public var thickness:Number;

        public function GraphicsStroke(
            thickness:Number = NaN,
            pixelHinting:Boolean = false,
            scaleMode:String = "normal",
            caps:String = "none",
            joints:String = "round",
            miterLimit:Number = 3.0,
            fill:IGraphicsFill = null
        ) {
            this.thickness = thickness;
            this.pixelHinting = pixelHinting;

            if (scaleMode != "none" && scaleMode != "horizontal" && scaleMode != "vertical" && scaleMode != "normal") {
                Error.throwError(ArgumentError, 2008, "scaleMode");
            }
            this._scaleMode = scaleMode;

            if (caps != "none" && caps != "square" && caps != "round") {
                Error.throwError(ArgumentError, 2008, "caps");
            }
            this._caps = caps;

            if (joints != "miter" && joints != "bevel" && joints != "round") {
                Error.throwError(ArgumentError, 2008, "joints");
            }
            this._joints = joints;

            this.miterLimit = miterLimit;
            this.fill = fill;
        }

        public function get caps():String {
            return this._caps;
        }
        public function set caps(value:String):void {
            if (value != "none" && value != "square" && value != "round") {
                Error.throwError(ArgumentError, 2008, "caps");
            } else {
                this._caps = value;
            }
        }

        public function get joints():String {
            return this._joints;
        }
        public function set joints(value:String):void {
            if (value != "miter" && value != "bevel" && value != "round") {
                Error.throwError(ArgumentError, 2008, "joints");
            } else {
                this._joints = value;
            }
        }

        public function get scaleMode():String {
            return this._scaleMode;
        }
        public function set scaleMode(value:String):void {
            if (value != "none" && value != "horizontal" && value != "vertical" && value != "normal") {
                Error.throwError(ArgumentError, 2008, "scaleMode");
            } else {
                this._scaleMode = value;
            }
        }
    }
}
