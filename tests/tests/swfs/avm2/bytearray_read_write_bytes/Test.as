package {
    import flash.display.MovieClip;
    import flash.utils.ByteArray;

    // Runs writeBytes and readBytes with a separate ByteArray, the same
    // ByteArray and an empty ByteArray as the argument. This array starts with
    // the bytes 01..08 at a given position, a separate argument with 01..08
    // (writeBytes) or 01..04 at position 1 (readBytes).
    //
    // Tests every combination of:
    // - writeBytes: the offset and the length; the position of this array
    //   (including past the end) and the range copied within the same array.
    // - readBytes: the position of this array and the length; the position,
    //   the offset in the argument and the kind of argument; all of these
    //   with an empty this array.
    // The kind of argument and the position are also tested separately.
    // Offsets and lengths include values around the end of the arrays
    // and around the uint range.
    public class Test extends MovieClip {
        private static const MAX:Number = 4294967295;

        public function Test() {
            var o:*, l:*, p:*, k:*, range:Array;

            trace("// writeBytes: offset x length");
            for each (o in [0, 2, 3, 8, 9, 0x7FFFFFFF, MAX]) {
                for each (l in [0, 1, 4, 5, 6, 7, 8, MAX - 1, MAX]) {
                    run("writeBytes", 8, 0, o, l, "other");
                }
            }

            trace("// writeBytes: position x range");
            for each (p in [0, 3, 8, 10]) {
                for each (range in [[0, 0], [3, 0], [0, 3], [2, 4], [0, 8]]) {
                    run("writeBytes", 8, p, range[0], range[1], "same");
                }
            }

            trace("// writeBytes: argument");
            for each (range in [[0, 0], [2, 4], [0, 1]]) {
                for each (k in ["other", "same", "empty"]) {
                    run("writeBytes", 8, 3, range[0], range[1], k);
                }
            }

            trace("// writeBytes: position of an error");
            for each (p in [0, 3, 8, 10]) {
                run("writeBytes", 8, p, 9, 0, "other");
            }

            trace("// readBytes: position x length");
            for each (p in [0, 2, 3, 6, 8, 10]) {
                for each (l in [0, 1, 5, 6, 7, 8, MAX - 1, MAX]) {
                    run("readBytes", 8, p, 0, l, "other");
                }
            }

            trace("// readBytes: position x offset x argument");
            for each (p in [3, 10]) {
                for each (o in [0, 2, 4, 6, 9, 10]) {
                    for each (k in ["other", "same", "empty"]) {
                        run("readBytes", 8, p, o, 0, k);
                    }
                }
            }
            for each (o in [0, 2, 4, 6, 10]) {
                for each (k in ["other", "same", "empty"]) {
                    run("readBytes", 8, 3, o, 2, k);
                }
            }

            trace("// readBytes: offset wrapping around");
            for each (p in [0, 3]) {
                for each (l in [0, 1, 2, 5, 6]) {
                    run("readBytes", 8, p, MAX, l, "other");
                }
            }

            trace("// readBytes: empty this");
            for each (p in [0, 2]) {
                for each (o in [0, 1, 2, 3]) {
                    for each (l in [0, 1]) {
                        for each (k in ["other", "same", "empty"]) {
                            run("readBytes", 0, p, o, l, k);
                        }
                    }
                }
            }

            trace("// null");
            run("writeBytes", 8, 3, 0, 0, "null");
            run("readBytes", 8, 3, 0, 0, "null");
        }

        private static function run(method:String, length:int, position:int, offset:Number, count:Number, kind:String):void {
            var self:ByteArray = make(length, position);
            var arg:ByteArray = null;
            if (kind == "same") {
                arg = self;
            } else if (kind == "empty") {
                arg = make(0, 0);
            } else if (kind == "other") {
                arg = method == "writeBytes" ? make(8, 5) : make(4, 1);
            }
            trace(method + "(" + kind + ", " + offset + ", " + count + ") on " + dump(self));
            try {
                self[method](arg, offset, count);
            } catch (e:Error) {
                trace("  " + Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
            trace("  this: " + dump(self));
            if (arg != null && arg != self) {
                trace("  argument: " + dump(arg));
            }
        }

        private static function make(length:int, position:int):ByteArray {
            var bytes:ByteArray = new ByteArray();
            for (var i:int = 0; i < length; i++) {
                bytes.writeByte(i + 1);
            }
            bytes.position = position;
            return bytes;
        }

        private static function dump(bytes:ByteArray):String {
            var hex:Array = [];
            for (var i:int = 0; i < bytes.length; i++) {
                hex.push((bytes[i] < 16 ? "0" : "") + bytes[i].toString(16));
            }
            return "[" + hex.join(" ") + "] position=" + bytes.position;
        }
    }
}
