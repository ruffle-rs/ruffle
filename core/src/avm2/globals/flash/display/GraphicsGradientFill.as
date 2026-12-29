package flash.display {
    import flash.geom.Matrix;

    [API("662")]
    public final class GraphicsGradientFill implements IGraphicsFill, IGraphicsData {
        [Ruffle(NativeAccessible)]
        public var alphas:Array;

        [Ruffle(NativeAccessible)]
        public var colors:Array;

        [Ruffle(NativeAccessible)]
        public var focalPointRatio:Number;

        [Ruffle(NativeAccessible)]
        public var matrix:Matrix;

        [Ruffle(NativeAccessible)]
        public var ratios:Array;

        [Ruffle(NativeAccessible)]
        private var _interpolationMethod:String;

        [Ruffle(NativeAccessible)]
        private var _spreadMethod:String;

        [Ruffle(NativeAccessible)]
        private var _type:String;

        public function GraphicsGradientFill(
            type:String = "linear",
            colors:Array = null,
            alphas:Array = null,
            ratios:Array = null,
            matrix:* = null,
            spreadMethod:* = SpreadMethod.PAD,
            interpolationMethod:String = InterpolationMethod.RGB,
            focalPointRatio:Number = 0.0
        ) {
            this.alphas = alphas;
            this.colors = colors;
            this.focalPointRatio = focalPointRatio;
            this.matrix = matrix;
            this.ratios = ratios;

            // It's converted to a string once, before other arguments are validated.
            var spreadMethodString:String = spreadMethod;

            if (type != GradientType.LINEAR && type != GradientType.RADIAL) {
                Error.throwError(ArgumentError, 2008, "type");
            }
            this._type = type;

            if (spreadMethodString != SpreadMethod.PAD && spreadMethodString != SpreadMethod.REFLECT && spreadMethodString != SpreadMethod.REPEAT) {
                Error.throwError(ArgumentError, 2008, "spreadMethod");
            }
            this._spreadMethod = spreadMethodString;

            if (interpolationMethod != InterpolationMethod.RGB && interpolationMethod != InterpolationMethod.LINEAR_RGB) {
                Error.throwError(ArgumentError, 2008, "interpolationMethod");
            }
            this._interpolationMethod = interpolationMethod;
        }

        public function get type():String {
            return this._type;
        }
        public function set type(value:String):* {
            if (value != GradientType.LINEAR && value != GradientType.RADIAL) {
                Error.throwError(ArgumentError, 2008, "type");
            } else {
                this._type = value;
            }
        }

        public function get spreadMethod():String {
            return this._spreadMethod;
        }
        public function set spreadMethod(value:String):* {
            if (value != SpreadMethod.PAD && value != SpreadMethod.REFLECT && value != SpreadMethod.REPEAT) {
                Error.throwError(ArgumentError, 2008, "spreadMethod");
            } else {
                this._spreadMethod = value;
            }
        }

        public function get interpolationMethod():String {
            return this._interpolationMethod;
        }
        public function set interpolationMethod(value:String):* {
            if (value != InterpolationMethod.RGB && value != InterpolationMethod.LINEAR_RGB) {
                Error.throwError(ArgumentError, 2008, "interpolationMethod");
            } else {
                this._interpolationMethod = value;
            }
        }
    }
}
