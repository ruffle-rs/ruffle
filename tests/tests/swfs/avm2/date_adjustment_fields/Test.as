
package {
    import flash.display.Sprite;

    public class Test extends Sprite {
        public function Test() {
            run("setUTCFullYear", []);
            run("setUTCMonth", []);
            run("setUTCDate", []);
            run("setUTCHours", []);
            run("setUTCMinutes", []);
            run("setUTCSeconds", []);
            run("setUTCMilliseconds", []);

            runWithExtras("setUTCFullYear", [2000, 0, 1]);
            runWithExtras("setUTCMonth", [0, 1]);
            runWithExtras("setUTCDate", [1]);
            runWithExtras("setUTCHours", [1, 2, 3, 4]);
            runWithExtras("setUTCMinutes", [1, 2, 3]);
            runWithExtras("setUTCSeconds", [1, 2]);
            runWithExtras("setUTCMilliseconds", [1]);

            runWithExtras("setFullYear", [2000, 0, 1]);
            runWithExtras("setMonth", [0, 1]);
            runWithExtras("setDate", [1]);
            runWithExtras("setHours", [1, 2, 3, 4]);
            runWithExtras("setMinutes", [1, 2, 3]);
            runWithExtras("setSeconds", [1, 2]);
            runWithExtras("setMilliseconds", [1]);

            run("setUTCFullYear", [undefined]);
            run("setUTCHours", [undefined]);

            runNaNFields("setUTCFullYear", [2000, 0, 1]);
            runNaNFields("setUTCMonth", [0, 1]);
            runNaNFields("setUTCDate", [1]);

            runNaNFields("setFullYear", [2000, 0, 1]);
            runNaNFields("setMonth", [0, 1]);
            runNaNFields("setDate", [1]);
        }

        private function extraField(name:String, value:Number):Object {
            return {
                valueOf: function():Number {
                    trace("coerced:", name);
                    return value;
                }
            };
        }

        private function extra(argNumber:int):Object {
            return {
                valueOf: function():Number {
                    trace("extra argument #" + argNumber + " coerced");
                    return 8;
                }
            };
        }

        private function runWithExtras(name:String, args:Array):void {
            var timestamp:Number = 946728000123;

            trace("---", name, "with seven extra arguments");

            var baseline:Date = new Date(timestamp);
            var expected:Number = baseline[name].apply(baseline, args);

            var extended:Array = args.concat([
                extra(1), extra(2), extra(3), extra(4),
                extra(5), extra(6), extra(7)
            ]);

            var date:Date = new Date(timestamp);
            var result:Number = date[name].apply(date, extended);

            trace("same result:", result == expected);
            trace("same timestamp:", date.getTime() == baseline.getTime());
        }

        private function runNaNFields(name:String, args:Array):void {
            var timestamp:Number = 946728000123;
            var fields:Array = ["hour", "minute", "second", "millisecond"];

            for (var i:int = 0; i < fields.length; i++) {
                trace("---", name, "NaN in", fields[i]);

                var extended:Array = args.concat();

                for (var j:int = 0; j < fields.length; j++) {
                    extended.push(extraField(
                        fields[j], i == j ? NaN : 7
                    ));
                }

                var date:Date = new Date(timestamp);
                var result:Number = date[name].apply(date, extended);

                trace("result:", result);
                trace("stored:", date.getTime());
            }
        }

        private function run(name:String, args:Array):void {
            var date:Date = new Date(8639999999999999);

            trace("---", name, "args:", args.length);

            try {
                var result:Number = date[name].apply(date, args);
                trace("result:", result);
            } catch (e:Error) {
                trace("error:", e.errorID);
            }

            trace("stored:", date.getTime());
        }
    }
}
