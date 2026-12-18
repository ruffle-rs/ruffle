package {
    [Ruffle(CustomConstructor)]
    [Ruffle(CallHandler)]
    public final class Number {
        public static const MAX_VALUE:Number = 1.7976931348623157e+308;

        public static const MIN_VALUE:Number = 2.2250738585072014e-308;

        public static const NaN:Number = 0 / 0;

        public static const NEGATIVE_INFINITY:Number = -1 / 0;

        public static const POSITIVE_INFINITY:Number = 1 / 0;

        [API("680")]
        public static const E:Number = 2.718281828459045;

        [API("680")]
        public static const PI:Number = 3.141592653589793;

        [API("680")]
        public static const SQRT2:Number = 1.4142135623730951;

        [API("680")]
        public static const SQRT1_2:Number = 0.7071067811865476;

        [API("680")]
        public static const LN2:Number = 0.6931471805599453;

        [API("680")]
        public static const LN10:Number = 2.302585092994046;

        [API("680")]
        public static const LOG2E:Number = 1.4426950408889634;

        [API("680")]
        public static const LOG10E:Number = 0.4342944819032518;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function abs(x:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function acos(x:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function asin(x:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function atan(x:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function atan2(y:Number, x:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function ceil(x:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function cos(x:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function exp(x:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function floor(x:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function log(x:Number):Number;

        // NOTE: See the the comment in Math.as for why max and min are marked as FastCall

        [API("680")]
        [Ruffle(FastCall)]
        public static native function max(x:Number = NEGATIVE_INFINITY, y:Number = NEGATIVE_INFINITY, ...rest):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function min(x:Number = POSITIVE_INFINITY, y:Number = POSITIVE_INFINITY, ...rest):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function pow(x:Number, y:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function random():Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function round(x:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function sin(x:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function sqrt(x:Number):Number;

        [API("680")]
        [Ruffle(FastCall)]
        public static native function tan(x:Number):Number;

        {
            prototype.toExponential = function(digits:* = 0):String {
                var self:Number = this;
                return self.AS3::toExponential(digits);
            };

            prototype.toFixed = function(digits:* = 0):String {
                var self:Number = this;
                return self.AS3::toFixed(digits);
            };

            prototype.toPrecision = function(digits:* = 0):String {
                var self:Number = this;

                if (digits == undefined) {
                    return self.AS3::toString();
                }

                return self.AS3::toPrecision(digits);
            };

            prototype.toString = function(radix:* = 10):String {
                if (this === Number.prototype) {
                    return "0";
                }

                if (!(this is Number)) {
                    Error.throwError(TypeError, 1004, "Number.prototype.toString");
                }

                var self:Number = this;
                return self.AS3::toString(radix);
            };

            prototype.toLocaleString = prototype.toString;

            prototype.valueOf = function():* {
                if (this === Number.prototype) {
                    return 0;
                }

                if (!(this is Number)) {
                    Error.throwError(TypeError, 1004, "Number.prototype.valueOf");
                }

                return this;
            };

            prototype.setPropertyIsEnumerable("toExponential", false);
            prototype.setPropertyIsEnumerable("toFixed", false);
            prototype.setPropertyIsEnumerable("toPrecision", false);
            prototype.setPropertyIsEnumerable("toString", false);
            prototype.setPropertyIsEnumerable("toLocaleString", false);
            prototype.setPropertyIsEnumerable("valueOf", false);
        }

        public function Number(value:* = 0) {
            // The Number constructor is implemented natively:
            // this AS-defined method does nothing
        }

        // mode 0: toExponential
        // mode 1: toFixed
        // mode 2: toPrecision
        // The value parameter is deliberately untyped: typing it as Number
        // would coerce an int/uint receiver to a plain Number before the
        // native code can see it, and _convert needs to know the receiver
        // was an integer for toExponential (see number.rs).
        private static native function _convert(n:*, digits:int, mode:int):String;

        AS3 function toExponential(digits:* = 0):String {
            return Number._convert(this, int(digits), 0);
        }

        AS3 function toFixed(digits:* = 0):String {
            return Number._convert(this, int(digits), 1);
        }

        AS3 function toPrecision(digits:* = null):String {
            // Flash returns the plain string form of the number when no
            // precision is given (including an explicit null), rather than
            // treating it as a precision of 0, which would throw #1002.
            // This has to be checked here: _convert only sees the coerced
            // int, where undefined/null are indistinguishable from 0.
            if (digits == undefined) {
                return this.AS3::toString();
            }

            return Number._convert(this, int(digits), 2);
        }

        AS3 native function toString(radix:* = 10):String;

        AS3 native function valueOf():Number;

        public static const length:int = 1;
    }
}

