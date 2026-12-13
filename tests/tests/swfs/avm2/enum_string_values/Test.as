package {
    import flash.display.GraphicsTrianglePath;
    import flash.display.Sprite;
    import flash.geom.Matrix3D;
    import flash.geom.Vector3D;
    import flash.net.Socket;
    import flash.text.TextField;
    import flash.text.TextFormat;
    import flash.text.engine.FontDescription;
    import flash.utils.ByteArray;

    // Tests which strings enum-like properties and method arguments accept,
    // from ByteArray.endian to the orientationStyle of Matrix3D.decompose.
    //
    // Each accepted value is tried as written (except "lzma", which Ruffle
    // only supports when built with the lzma feature) and with its case
    // changed, along with other strings and null (and undefined for
    // TextFormat.display). The result, or the stack trace of the caught
    // error, is traced.
    //
    // ByteArray.deflate is also called, and inflate on bytes that aren't
    // compressed.
    public class Test extends Sprite {
        private static const ENDIANS:Array = [
            "bigEndian", "littleEndian", "BIGENDIAN", "bigendian", "BigEndian",
            "LittleEndian", "", "foo", null
        ];

        private static const CULLINGS:Array = [
            "none", "positive", "negative", "Positive", "NEGATIVE", "None", "",
            "foo", null
        ];

        private static const INVALID_ALGORITHMS:Array = [
            "ZLIB", "Zlib", "Deflate", "DEFLATE", "LZMA", "Lzma", "", "foo", null
        ];

        private static const ORIENTATIONS:Array = [
            "eulerAngles", "axisAngle", "quaternion", "EulerAngles",
            "EULERANGLES", "axisangle", "AxisAngle", "Quaternion", "QUATERNION",
            "", "foo", null
        ];

        public function Test() {
            testByteArrayEndian();
            testSocketEndian();
            testAutoSize();
            testDisplay();

            testTrianglePathCulling();
            testTrianglePathConstructor();

            testFontDescription("fontWeight", "bold", [
                "normal", "bold", "Bold", "NORMAL", "", "foo", null
            ]);
            testFontDescription("fontPosture", "italic", [
                "normal", "italic", "Italic", "NORMAL", "", "foo", null
            ]);
            testFontDescription("fontLookup", "embeddedCFF", [
                "device", "embeddedCFF", "Device", "embeddedcff", "EMBEDDEDCFF",
                "", "foo", null
            ]);
            testFontDescription("renderingMode", "normal", [
                "normal", "cff", "CFF", "Normal", "", "foo", null
            ]);
            testFontDescription("cffHinting", "none", [
                "none", "horizontalStem", "None", "horizontalstem",
                "HORIZONTALSTEM", "", "foo", null
            ]);

            testCompress();
            testUncompress();
            testDeflateAndInflate();

            testDecompose();
            testRecompose();

            trace("// Done");
        }

        private static function testByteArrayEndian():void {
            trace("// ByteArray.endian");
            for each (var endian:* in ENDIANS) {
                var bytes:ByteArray = new ByteArray();
                bytes.endian = "littleEndian";
                traceSet(bytes, "endian", endian);
            }
        }

        private static function testSocketEndian():void {
            trace("// Socket.endian");
            for each (var endian:* in ENDIANS) {
                var socket:Socket = new Socket();
                socket.endian = "littleEndian";
                traceSet(socket, "endian", endian);
            }
        }

        private static function testAutoSize():void {
            trace("// TextField.autoSize");
            var autoSizes:Array = [
                "none", "left", "center", "right", "LEFT", "Left", "CENTER",
                "RIGHT", "None", "", "foo", null
            ];
            for each (var autoSize:* in autoSizes) {
                var field:TextField = new TextField();
                field.autoSize = "right";
                traceSet(field, "autoSize", autoSize);
            }
        }

        private static function testDisplay():void {
            trace("// TextFormat.display");
            var displays:Array = [
                "block", "inline", "none", "BLOCK", "Inline", "None", "", "foo",
                null, undefined
            ];
            for each (var display:* in displays) {
                var format:TextFormat = new TextFormat();
                format.display = "inline";
                traceSet(format, "display", display);
            }
        }

        private static function testTrianglePathCulling():void {
            trace("// GraphicsTrianglePath.culling");
            for each (var culling:* in CULLINGS) {
                var path:GraphicsTrianglePath = new GraphicsTrianglePath(triangle());
                traceSet(path, "culling", culling);
            }
        }

        private static function testTrianglePathConstructor():void {
            trace("// GraphicsTrianglePath constructor");
            for each (var culling:* in CULLINGS) {
                traceResult(describe(culling), function():* {
                    var path:GraphicsTrianglePath =
                        new GraphicsTrianglePath(triangle(), null, null, culling);

                    return describe(path.culling);
                });
            }
        }

        private static function testFontDescription(
            property:String,
            initial:String,
            values:Array
        ):void {
            trace("// FontDescription." + property);
            for each (var value:* in values) {
                var font:FontDescription = new FontDescription();
                font[property] = initial;
                traceSet(font, property, value);
            }
        }

        private static function testCompress():void {
            trace("// ByteArray.compress");
            var algorithms:Array = ["zlib", "deflate"].concat(INVALID_ALGORITHMS);
            for each (var algorithm:* in algorithms) {
                traceResult(describe(algorithm), function():* {
                    hello().compress(algorithm);

                    return "compressed";
                });
            }
        }

        private static function testUncompress():void {
            trace("// ByteArray.uncompress");
            traceUncompress("zlib", "zlib");
            traceUncompress("deflate", "deflate");
            for each (var algorithm:* in INVALID_ALGORITHMS) {
                traceUncompress("zlib", algorithm);
            }
        }

        private static function testDeflateAndInflate():void {
            trace("// ByteArray.deflate + inflate");
            traceResult("deflate", function():* {
                hello().deflate();

                return "deflated";
            });
            traceResult("inflate on plain data", function():* {
                hello().inflate();

                return "inflated";
            });
        }

        private static function testDecompose():void {
            trace("// Matrix3D.decompose");
            for each (var orientation:* in ORIENTATIONS) {
                traceResult(describe(orientation), function():* {
                    var components:Vector.<Vector3D> =
                        new Matrix3D().decompose(orientation);

                    return components.length + " components";
                });
            }
        }

        private static function testRecompose():void {
            trace("// Matrix3D.recompose");
            var identity:Vector.<Vector3D> = new Matrix3D().decompose("quaternion");
            for each (var orientation:* in ORIENTATIONS) {
                traceResult(describe(orientation), function():* {
                    return new Matrix3D().recompose(identity, orientation);
                });
            }
        }

        private static function triangle():Vector.<Number> {
            return Vector.<Number>([0, 0, 10, 0, 0, 10]);
        }

        private static function hello():ByteArray {
            var bytes:ByteArray = new ByteArray();
            bytes.writeUTFBytes("hello");

            return bytes;
        }

        private static function traceSet(object:Object, property:String, value:*):void {
            traceResult(describe(value), function():* {
                object[property] = value;

                return describe(object[property]);
            });
        }

        private static function traceUncompress(
            compressedWith:String,
            algorithm:*
        ):void {
            var bytes:ByteArray = hello();
            bytes.compress(compressedWith);

            var label:String = describe(algorithm) + " on " + compressedWith + " data";
            traceResult(label, function():* {
                bytes.uncompress(algorithm);

                return describe(bytes.toString());
            });
        }

        private static function traceResult(label:String, f:Function):void {
            try {
                trace(label + " -> " + f());
            } catch (e:Error) {
                trace(label + " -> " + e.getStackTrace());
            }
        }

        private static function describe(value:*):String {
            return value is String ? "\"" + value + "\"" : String(value);
        }
    }
}
