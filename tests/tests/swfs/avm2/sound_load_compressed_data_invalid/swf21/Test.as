package {
    import flash.display.Sprite;
    import flash.media.Sound;
    import flash.utils.ByteArray;

    // Tests Sound.loadCompressedDataFromByteArray and
    // Sound.loadPCMFromByteArray with arguments and data which aren't valid.
    public class Test extends Sprite {
        // A header of an MPEG-1 Layer III frame: 128 kbps, 44100 Hz, stereo
        private static const MP3_HEADER:Array = [0xFF, 0xFB, 0x90, 0x04];

        public function Test() {
            trace("// loadCompressedDataFromByteArray");
            for each (var length:* in [0, 1, 10, 11, -1, uint.MAX_VALUE]) {
                run("10 zeros, length " + length, function(sound:Sound, bytes:ByteArray):void {
                    bytes.length = 10;
                    sound.loadCompressedDataFromByteArray(bytes, length);
                });
            }
            run("null", function(sound:Sound, bytes:ByteArray):void {
                sound.loadCompressedDataFromByteArray(null, 0);
            });
            run("null, length 1", function(sound:Sound, bytes:ByteArray):void {
                sound.loadCompressedDataFromByteArray(null, 1);
            });
            run("empty", function(sound:Sound, bytes:ByteArray):void {
                sound.loadCompressedDataFromByteArray(bytes, 0);
            });
            run("position at the end", function(sound:Sound, bytes:ByteArray):void {
                writeFrames(bytes, 2);
                sound.loadCompressedDataFromByteArray(bytes, bytes.length);
            });
            run("text", function(sound:Sound, bytes:ByteArray):void {
                bytes.writeUTFBytes("this is not a sound, this is not a sound, this is not a sound");
                bytes.position = 0;
                sound.loadCompressedDataFromByteArray(bytes, bytes.length);
            });
            run("header only", function(sound:Sound, bytes:ByteArray):void {
                for each (var byte:int in MP3_HEADER) {
                    bytes.writeByte(byte);
                }
                bytes.position = 0;
                sound.loadCompressedDataFromByteArray(bytes, bytes.length);
            });
            run("ID3 header only", function(sound:Sound, bytes:ByteArray):void {
                bytes.writeUTFBytes("ID3");
                bytes.length = 10;
                bytes.position = 0;
                sound.loadCompressedDataFromByteArray(bytes, bytes.length);
            });
            run("2 frames, twice", function(sound:Sound, bytes:ByteArray):void {
                writeFrames(bytes, 2);
                bytes.position = 0;
                sound.loadCompressedDataFromByteArray(bytes, bytes.length);
                trace("  after the first call: " + bytes.position);
                bytes.position = 0;
                sound.loadCompressedDataFromByteArray(bytes, bytes.length);
            });

            trace("// loadPCMFromByteArray");
            var valid:Array = [10, "float", true, 44100];
            var changes:Array = [
                [0, [0, 10, 11, -1, uint.MAX_VALUE]],
                [1, ["float", "short", "Float", "int", "", null]],
                [2, [true, false]],
                [3, [44100, 22050, 11025, 5512.5, 5512, 8000, 48000, 0, -1, Infinity]]
            ];
            for each (var change:Array in changes) {
                for each (var value:* in change[1]) {
                    var args:Array = valid.concat();
                    args[change[0]] = value;
                    run(args[0] + ", " + args[1] + ", " + args[2] + ", " + args[3], function(sound:Sound, bytes:ByteArray):void {
                        // 10 stereo samples
                        bytes.length = 80;
                        sound.loadPCMFromByteArray(bytes, args[0], args[1], args[2], args[3]);
                    });
                }
            }
            run("null", function(sound:Sound, bytes:ByteArray):void {
                sound.loadPCMFromByteArray(null, 0);
            });
            run("null, invalid format", function(sound:Sound, bytes:ByteArray):void {
                sound.loadPCMFromByteArray(null, 1, "invalid", true, 1);
            });
            run("invalid format and rate, too many samples", function(sound:Sound, bytes:ByteArray):void {
                sound.loadPCMFromByteArray(bytes, 1, "invalid", true, 1);
            });
        }

        private function writeFrames(bytes:ByteArray, count:int):void {
            for (var i:int = 0; i < count; i++) {
                for each (var byte:int in MP3_HEADER) {
                    bytes.writeByte(byte);
                }
                bytes.length += 413;
                bytes.position = bytes.length;
            }
        }

        private function run(name:String, callback:Function):void {
            var sound:Sound = new Sound();
            for each (var type:String in ["open", "progress", "complete", "id3", "ioError"]) {
                sound.addEventListener(type, function(event:*):void {
                    trace("  " + event);
                });
            }
            var bytes:ByteArray = new ByteArray();
            trace(name);
            try {
                callback(sound, bytes);
                trace("  no error");
            } catch (e:Error) {
                trace("  " + Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
            trace("  position " + bytes.position + ", loaded " + sound.bytesLoaded + "/" + sound.bytesTotal + ", url " + sound.url + ", length " + sound.length);
        }
    }
}
