package {
    import flash.display.MovieClip;

    // Calls every Date setter on a valid and on an invalid date, with all
    // arguments, no arguments, the first argument only and NaN arguments.
    // Arguments with valueOf show the order of coercion for every setter, also
    // when the date is invalid or an argument is NaN or throws. Then calls one
    // setter with argument values of other types and out of range, and the
    // string methods and the remaining getters on an invalid date.
    //
    // Local setters are traced with local getters and UTC setters with UTC
    // getters, so that the output doesn't depend on the timezone of the
    // machine. Each setter's return value is compared with getTime().
    public class Test extends MovieClip {
        // [name, values for each argument]
        private static const SETTERS:Array = [
            ["Milliseconds", [250]],
            ["Seconds", [17, 250]],
            ["Minutes", [30, 17, 250]],
            ["Hours", [15, 30, 17, 250]],
            ["Date", [12]],
            ["Month", [3, 12]],
            ["FullYear", [2006, 3, 12]]
        ];

        public function Test() {
            var s:Array, utc:Boolean, valid:Boolean;

            trace("// argument shapes");
            for each (utc in [false, true]) for each (s in SETTERS) {
                var values:Array = s[1];
                var shapes:Array = [values, [], values.slice(0, 1), [NaN].concat(values.slice(1))];
                if (values.length > 1) {
                    shapes.push(values.slice(0, -1).concat([NaN]));
                }
                for each (valid in [true, false]) for each (var shape:Array in shapes) {
                    call(utc, s[0], valid, shape);
                }
            }

            trace("// coercion");
            for each (utc in [false, true]) for each (s in SETTERS) for each (valid in [true, false]) {
                var args:Array = [];
                for (var i:int = 0; i < s[1].length; i++) {
                    args.push(noisy("arg" + i, s[1][i]));
                }
                call(utc, s[0], valid, args);
            }
            call(true, "Hours", true, [noisy("hour", NaN), noisy("min", 30), noisy("sec", 17), noisy("ms", 250)]);
            call(true, "Hours", true, [noisy("hour", 15), noisy("min", NaN), noisy("sec", 17), noisy("ms", 250)]);
            call(true, "Hours", false, [noisy("hour", NaN), noisy("min", 30), noisy("sec", 17), noisy("ms", 250)]);
            call(false, "FullYear", true, [noisy("year", 2006), throwing("month"), noisy("day", 12)]);

            trace("// argument values");
            var argumentValues:Array = [1.9, -1.9, -1, -1 / Infinity, 1e20, Infinity, -Infinity, "5", " 5",
                "0x10", "1e3", "", "x", null, undefined, true, false, {}, [], [7]];
            for each (var value:* in argumentValues) {
                call(true, "Milliseconds", true, [value]);
            }
            call(true, "FullYear", true, [99]);

            trace("// strings and getters of an invalid date");
            var invalid:Date = new Date(NaN);
            for each (var m:String in ["toString", "toDateString", "toTimeString", "toLocaleString",
                    "toLocaleDateString", "toLocaleTimeString", "toUTCString", "valueOf",
                    "getTimezoneOffset", "getDay", "getUTCDay"]) {
                trace(m + "(): " + invalid[m]());
            }
            trace("String(): " + String(invalid));
        }

        private static function call(utc:Boolean, setter:String, valid:Boolean, args:Array):void {
            var name:String = "set" + (utc ? "UTC" : "") + setter;
            var d:Date;
            if (!valid) {
                d = new Date(NaN);
            } else if (utc) {
                d = new Date(Date.UTC(1999, 0, 1, 1, 1, 1, 1));
            } else {
                d = new Date(1999, 0, 1, 1, 1, 1, 1);
            }
            trace(name + "(" + args.map(describe).join(", ") + ") on " + (valid ? "valid" : "invalid") + " date");
            try {
                var ret:* = d[name].apply(d, args);
                var same:Boolean = ret === d.getTime() || (isNaN(ret) && isNaN(d.getTime()));
                trace("  " + fields(d, utc) + (same ? "" : ", returned " + ret));
            } catch (e:Error) {
                trace("  " + Object(e).constructor);
                trace("  " + e.getStackTrace());
                trace("  " + fields(d, utc));
            }
        }

        private static function describe(value:*, ...rest):String {
            if (value is String) {
                return "\"" + value + "\"";
            }
            if (value is Array) {
                return "[" + value + "]";
            }
            if (value is Number && value == 0 && 1 / value < 0) {
                return "-0";
            }
            return String(value);
        }

        private static function noisy(name:String, value:Number):Object {
            return {
                valueOf: function():Number { trace("  " + name + ".valueOf()"); return value; },
                toString: function():String { return name; }
            };
        }

        private static function throwing(name:String):Object {
            return {
                valueOf: function():Number { trace("  " + name + ".valueOf()"); throw new Error(name); },
                toString: function():String { return name; }
            };
        }

        private static function fields(d:Date, utc:Boolean):String {
            if (utc) {
                return [d.fullYearUTC, d.monthUTC, d.dateUTC, d.hoursUTC, d.minutesUTC,
                    d.secondsUTC, d.millisecondsUTC].join(" ") + " UTC";
            }
            return [d.fullYear, d.month, d.date, d.hours, d.minutes, d.seconds, d.milliseconds].join(" ");
        }
    }
}
