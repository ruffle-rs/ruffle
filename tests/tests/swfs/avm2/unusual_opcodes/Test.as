package {
    import flash.display.Loader;
    import flash.display.MovieClip;
    import flash.events.Event;
    import flash.system.ApplicationDomain;
    import flash.system.LoaderContext;

    // Every case is a generated SWF that defines one function, which is called
    // with different values.
    public class Test extends MovieClip {
        private var cases:Array = [];
        private var frames:int = 0;

        private var values:Array = [
            0, 1, -1, 2.5, -2.5, NaN, Infinity, 2147483647, -2147483648, 4294967295, 4294967296.5,
            true, false, "", "3", "0x10", "abc", null, undefined, {}, [4], {valueOf: function():* { return 7; }}
        ];

        public function Test() {
            unary("negatei");
            unary("incrementi");
            unary("decrementi");
            unary("increment");
            unary("decrement");
            unary("bitnot");
            unary("negate");
            unary("not");
            unary("typeof");
            unary("checkfilter");
            unary("escxattr");
            unary("escxelem");
            unary("sxi1");
            unary("sxi8");
            unary("sxi16");
            unary("converto");
            unary("coerceo");
            unary("coerceb");
            unary("coercei");
            unary("coerceu");
            unary("coerced");
            unary("coerces");
            unary("convertb");
            unary("converti");
            unary("convertu");
            unary("convertd");
            unary("converts");

            local("declocal");
            local("inclocal");
            local("declocali");
            local("inclocali");

            binary("addi");
            binary("subtracti");
            binary("multiplyi");

            var arrayAndIndex:Array = [
                [[1, 2, 3], 0], [[1, 2, 3], 1], [[1, 2, 3], 3], [[1, 2, 3], -1], [[1, 2, 3], 1.5],
                [[1, 2, 3], "1"], [[], 0], ["abc", 0], [5, 0], [null, 0], [undefined, 0]
            ];
            test("hasnext", ["*", "int"], "getlocal1 getlocal2 hasnext returnvalue", arrayAndIndex);
            test("nextname", ["*", "int"], "getlocal1 getlocal2 nextname returnvalue", arrayAndIndex);
            test("nextvalue", ["*", "int"], "getlocal1 getlocal2 nextvalue returnvalue", arrayAndIndex);

            test("bkpt", [], "bkpt pushbyte 1 returnvalue", [[]]);
            test("bkptline", [], "bkptline 5 pushbyte 1 returnvalue", [[]]);
            test("timestamp", [], "timestamp pushbyte 1 returnvalue", [[]]);
            test("debug", [], "debug 1 'a' 0 0 pushbyte 1 returnvalue", [[]]);

            test("pushbyte 200", [], "pushbyte 200 returnvalue", [[]]);
            test("pushshort 65535", [], "pushshort 65535 returnvalue", [[]]);
            test("pushshort 32768", [], "pushshort 32768 returnvalue", [[]]);
            test("pushshort 65536", [], "pushshort 65536 returnvalue", [[]]);
            test("pushint -5", [], "pushint #-5 returnvalue", [[]]);

            test("getglobalslot", [], "getlocal0 pushscope getglobalslot 1 returnvalue", [[]]);
            test("setglobalslot", ["*"], "getlocal0 pushscope getlocal1 setglobalslot 1 getglobalslot 1 returnvalue", all());
            test("getglobalscope", [], "getlocal0 pushscope getglobalscope getlocal0 strictequals returnvalue", [[]]);
            test("getslot on a property", [], "getlocal0 getslot 1 returnvalue", [[]]);

            test("applytype without arguments", ["*"], "getlocal1 applytype 0 returnvalue", [[Object], [null], [5]]);
            test("applytype with one argument", ["*"], "getlocal1 getlocal1 applytype 1 returnvalue", [[Object], [null], [5]]);
            test("applytype with two arguments", ["*"], "getlocal1 getlocal1 getlocal1 applytype 2 returnvalue", [[Object], [null], [5]]);
            test("newobject with a duplicate", [], "pushstring 'a' pushbyte 1 pushstring 'a' pushbyte 2 newobject 2 getproperty @a returnvalue", [[]]);
            test("newarray", ["*"], "getlocal1 pushbyte 2 newarray 2 returnvalue", [[1], [null], [undefined]]);
            test("lookupswitch", ["int"], "getlocal1 lookupswitch +13 1 +16 +19 nop nop pushbyte 1 returnvalue pushbyte 2 returnvalue pushbyte 3 returnvalue", [[0], [1], [2], [-1]]);
            test("swap", ["*", "*"], "getlocal1 getlocal2 swap subtract returnvalue", [[5, 2]]);
            test("kill", ["*"], "kill 1 getlocal1 returnvalue", [[5]]);
            test("throw", ["*"], "getlocal1 throw", [[5], [null], [undefined], ["thrown"]]);
            test("pushwith", ["*"], "getlocal1 pushwith getlex @a returnvalue", [[{a: 1}], [{}], [null], [undefined], [5]]);
            test("pushscope", ["*"], "getlocal1 pushscope getlex @a returnvalue", [[{a: 1}], [{}], [null], [undefined], [5]]);
            test("dxns", [], "getlocal0 pushscope dxns 'a' getlex @XML pushstring '<b/>' construct 1 getproperty @c returnvalue", [[]], 0x40);
            test("dxnslate", ["*"], "getlocal1 dxnslate returnvoid", [["a"], [null], [undefined], [5]], 0x40);

            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function all():Array {
            return values.map(function(value:*, ...rest):Array { return [value]; });
        }

        private function unary(op:String):void {
            test(op, ["*"], "getlocal1 " + op + " returnvalue", all());
        }

        private function local(op:String):void {
            test(op, ["*"], op + " 1 getlocal1 returnvalue", all());
        }

        private function binary(op:String):void {
            test(op, ["*", "*"], "getlocal1 getlocal2 " + op + " returnvalue", [
                [1, 2], [2147483647, 1], [-2147483648, 1], [-2147483648, -1], [2147483647, 2147483647],
                [2.5, 2.5], ["2", "3"], ["a", 1], [NaN, 1], [null, 1], [undefined, 1], [true, true],
                [4294967295, 1], [{}, 1], [[2], [3]]
            ]);
        }

        private function test(name:String, params:Array, code:String, args:Array, flags:int = 0):void {
            var abc:AbcAssembler = new AbcAssembler();
            abc.addScript({code: "returnvoid"}, [
                {name: "slot", kind: "slot", id: 1, type: "int"},
                {name: "run", kind: "method", method: {params: params, code: code, flags: flags}}
            ]);

            var loader:Loader = new Loader();
            var domain:ApplicationDomain = new ApplicationDomain();
            cases.push([name, domain, args]);
            loader.loadBytes(abc.toSwf(), new LoaderContext(false, domain));
        }

        private function onEnterFrame(event:Event):void {
            frames++;
            if (frames < 5) {
                return;
            }
            removeEventListener(Event.ENTER_FRAME, onEnterFrame);
            for each (var test:Array in cases) {
                trace("// " + test[0]);
                for each (var args:Array in test[2]) {
                    var name:String = args.map(function(value:*, ...rest):String { return describe(value); }).join(", ");
                    try {
                        var run:Function = test[1].getDefinition("run");
                        trace(name + ": " + describe(run.apply(null, args)));
                    } catch (e:*) {
                        trace(name + ": thrown " + (e is Error ? Object(e).constructor + "\n  " + e.getStackTrace() : describe(e)));
                    }
                }
            }
            trace("done");
        }

        private function describe(value:*):String {
            if (value is String) {
                return "'" + value + "'";
            }
            if (value is Array) {
                return "[" + value + "]";
            }
            return String(value);
        }
    }
}
