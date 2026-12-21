package {
    import flash.display.MovieClip;

    // Parses dates written in each documented form, then with fields of other
    // lengths, values out of range and at the boundaries between fields,
    // other names, separators and whitespace. Then parses values that aren't
    // strings and the strings of Date objects.
    // Results of dates without a timezone are traced in local time and those
    // with one in UTC, so that the output doesn't depend on the timezone of
    // the machine.
    public class Test extends MovieClip {
        public function Test() {
            trace("// slash dates");
            local([
                "2006/04/12", "04/13/2006", "Apr/14/2006", "2006/4/15",
                "2006/04/6", "4/17/2006", "04/18/06", "Apr/19/06",
                "2006/13/12", "13/13/2006", "2006/00/12", "00/12/2006",
                "2006/04/31", "2006/04/32", "2006/04/00",
                "2006/04/12/01", "2006/04", "2006-04-12", "apr/12/2006",
                "APR/12/2006",
                "Apr/1/2006", "20060/04/12", "0000/04/12", "0006/04/12",
                "0069/12/31", "0070/12/31", "0100/04/12", "04/12/0006",
                "Apr/12/0006", "2006/+4/12",
                "2006/04/20 May"
            ]);

            trace("// times");
            local([
                "Apr 12 2006 15:30", "Apr 12 2006 15:30:17:00",
                "Apr 12 2006 5:30:17", "Apr 12 2006 15:3:17",
                "Apr 12 2006 24:10:00", "Apr 12 2006 25:20:00",
                "Apr 12 2006 22:60:00", "Apr 12 2006 23:58:60",
                "Apr 12 2006 69:00:00", "Apr 12 2006 70:00:00",
                "Apr 12 2006 23:69:00", "Apr 12 2006 23:70:00",
                "Apr 12 2006 23:00:69", "Apr 12 2006 23:00:70",
                "Apr 12 2006 99:99:99",
                "Apr 12 2006 3:4", "Apr 12 2006 15:30:17.5",
                "Apr 12 2006 15:30:17 15:30:17"
            ]);

            trace("// AM and PM");
            local([
                "Apr 12 2006 03:30:17 PM", "Apr 12 2006 03:30:17 AM",
                "Apr 12 2006 12:30:00 AM", "Apr 12 2006 12:30:00 PM",
                "Apr 12 2006 15:30:00 PM", "Apr 12 2006 PM 03:30:17",
                "Apr 12 2006 PM", "Apr 12 2006 03:30:17 pm",
                "Apr 12 2006 03:30:17PM"
            ]);

            trace("// names");
            local([
                "apr 12 2006", "APR 12 2006", "April 12 2006", "wed Apr 12 2006",
                "Wednesday Apr 12 2006", "Apr Wed 21 2006",
                "Wed Wed Apr 22 2006", "Apr 23 2006 May"
            ]);

            trace("// numbers");
            local([
                "Apr 0 2006", "Apr 31 2006", "Apr 69 2006", "Apr 12 70", "Apr 12 99",
                "Apr 12 100", "Apr 12 1969", "Apr 12 0006", "Apr 12 0070",
                "Apr 24 02006", "Apr 025 2006",
                "Apr +12 2006", "Apr -12 2006", "Apr 26, 2006",
                "Apr 12 2006 13", "27 Apr 2006", "2006 28 Apr", "Apr 12.0 2006",
                "Apr 0x0C 2006", "Apr 12 4294967296"
            ]);

            trace("// words and numbers without spaces");
            local([
                "Apr28 2006", "28Apr 2006", "Apr 12 2006Wed",
                "Apr/12/2006Wed", "Apr 12 2006 03:30:17Wed"
            ]);

            trace("// timezones");
            local(["Apr 12 2006 GMT", "Apr 12 2006 +"]);
            utc([
                "Apr 12 2006 UTC", "Apr 12 2006 GMT+0130",
                "Apr 12 2006 UTC-0130", "Apr 12 2006 GMT+02",
                "Apr 12 2006 GMT+3", "Apr 12 2006 GMT+01:30",
                "Apr 12 2006 GMT+2500", "Apr 12 2006 GMT+0075",
                "Apr 12 2006 gmt", "Apr 12 2006 GMTX0100",
                "Apr 12 2006 GMT+0100x", "Apr 12 2006 +0400",
                "Apr 12 2006 -0400", "Apr 12 2006 +5", "Apr 12 2006 +530",
                "Apr 12 2006 +12", "Apr 12 2006 +123", "Apr 12 2006 +12345",
                "Apr 12 2006 +5:30:17", "Apr 12 2006 -5:30:17",
                "Apr 12 2006 +5:30", "Apr 12 2006 PST", "Apr 12 2006 Z",
                "Apr 12 2006 GMT +0800", "Apr 12 2006 GMT UTC",
                "Apr 12 2006 UTC GMT+0100", "Apr 12 2006 +0100 -0100",
                "GMT+0600 Apr 12 2006", "Apr 12 2006 23:30:00 GMT-0100",
                "Apr 12 2006GMT+0700"
            ]);

            trace("// whitespace and empty");
            local([
                "", "   ", "Apr\t12\n2006", "Apr\r13\u000B2006",
                "Apr\u00A012 2006", "Apr\u300012 2006", " Apr 14 2006 "
            ]);

            trace("// other arguments");
            var noisy:Object = {
                toString: function():String { trace("  toString()"); return "Apr 15 2006"; },
                valueOf: function():Number { trace("  valueOf()"); return 0; }
            };
            trace("noisy object -> " + localFields(Date.parse(noisy)));
            var values:Array = [0, null, undefined];
            for each (var value:* in values) {
                trace(value + " -> " + Date.parse(value));
            }

            trace("// round trips, difference from the original time");
            var date:Date = new Date(Date.UTC(2006, 3, 12, 15, 30, 17, 250));
            trace("Date.parse(date) -> " + (Date.parse(date) - date.getTime()));
            for each (var method:String in ["toString", "toUTCString", "toLocaleString"]) {
                trace("Date.parse(date." + method + "()) -> " + (Date.parse(date[method]()) - date.getTime()));
            }
            trace("Date.parse(date.toDateString()) -> " + localFields(Date.parse(date.toDateString())));
            trace("new Date(\"Apr 16 2006 15:30\") -> " + localFields(new Date("Apr 16 2006 15:30").getTime()));
            trace("new Date(\"x\") -> " + new Date("x").getTime());
        }

        private static function local(dates:Array):void {
            for each (var s:String in dates) {
                trace(quote(s) + " -> " + localFields(Date.parse(s)));
            }
        }

        private static function localFields(ms:Number):String {
            var d:Date = new Date(ms);
            return isNaN(ms) ? "NaN" : [d.fullYear, d.month, d.date, d.hours, d.minutes, d.seconds].join(" ");
        }

        private static function utc(dates:Array):void {
            for each (var s:String in dates) {
                var ms:Number = Date.parse(s);
                var d:Date = new Date(ms);
                trace(quote(s) + " -> " + (isNaN(ms) ? "NaN" :
                    [d.fullYearUTC, d.monthUTC, d.dateUTC, d.hoursUTC, d.minutesUTC, d.secondsUTC].join(" ") + " UTC"));
            }
        }

        private static function quote(s:String):String {
            var out:String = "";
            for (var i:int = 0; i < s.length; i++) {
                var c:int = s.charCodeAt(i);
                out += (c < 32 || c > 126) ? "\\u" + ("000" + c.toString(16)).substr(-4) : s.charAt(i);
            }
            return "\"" + out + "\"";
        }
    }
}
