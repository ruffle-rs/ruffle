package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.IOErrorEvent;
    import flash.media.Sound;
    import flash.media.SoundChannel;
    import flash.media.SoundMixer;
    import flash.media.SoundTransform;
    import flash.net.URLRequest;
    import flash.utils.ByteArray;

    // SoundChannel.soundTransform once the sound is over: the channel keeps
    // the transform it had, however the sound ended, and a transform set after
    // that is kept too. The same goes for a sound that never starts.
    public class Test extends Sprite {
        private var frames:int = 0;
        private var channels:Object = {};
        private var names:Array = [];
        private var atComplete:Object = {};

        public function Test() {
            var sound:Sound = silence();

            var channel:SoundChannel = sound.play(0, 0, new SoundTransform(0.25, -0.5));
            SoundMixer.stopAll();
            trace("stopAll: " + describe(channel));

            channel = sound.play(0, 0, new SoundTransform(0.5, 0.25));
            channel.stop();
            trace("stopped: " + describe(channel));
            channel.soundTransform = new SoundTransform(0.125, -1);
            trace("stopped, then set: " + describe(channel));

            var loading:Sound = new Sound();
            loading.addEventListener(IOErrorEvent.IO_ERROR, onLoadError);
            loading.load(new URLRequest("missing.mp3"));
            channel = loading.play(0, 0, new SoundTransform(0.25, -0.5));
            trace("loading: " + describe(channel));
            channel.soundTransform = new SoundTransform(0.75, 0.5);
            trace("loading, then set: " + describe(channel));

            play(sound, "default", null);
            play(sound, "given to play", new SoundTransform(0.25, -0.5));
            play(sound, "set while playing", null);
            channels["set while playing"].soundTransform = new SoundTransform(0.75, 0.5);
            play(sound, "given to play, then set", new SoundTransform(0.25, -0.5));
            channels["given to play, then set"].soundTransform = new SoundTransform(2, 1);
            play(sound, "set after the end", new SoundTransform(0.25, -0.5));

            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        // About a second of silence: empty MPEG 1 layer 3 frames, 128 kbit/s at 44100 Hz.
        private function silence():Sound {
            var bytes:ByteArray = new ByteArray();
            for (var i:int = 0; i < 40; i++) {
                bytes.writeUnsignedInt(0xfffb9000);
                for (var j:int = 0; j < 413; j++) {
                    bytes.writeByte(0);
                }
            }
            bytes.position = 0;

            var sound:Sound = new Sound();
            sound.loadCompressedDataFromByteArray(bytes, bytes.length);
            return sound;
        }

        private function describe(channel:SoundChannel):String {
            var transform:SoundTransform = channel.soundTransform;
            return "volume " + transform.volume + ", pan " + transform.pan;
        }

        private function play(sound:Sound, name:String, transform:SoundTransform):void {
            var channel:SoundChannel = sound.play(0, 0, transform);
            channels[name] = channel;
            names.push(name);
            trace(name + ": playing, " + describe(channel));
            // The order the channels complete in isn't the order they were
            // started in, so what they report is kept until the end.
            channel.addEventListener(Event.SOUND_COMPLETE, function(e:Event):void {
                atComplete[name] = describe(channel);
                if (name == "set after the end") {
                    channel.soundTransform = new SoundTransform(0.5, 0.5);
                    atComplete[name] += "; once set, " + describe(channel);
                }
            });
        }

        private function onLoadError(e:IOErrorEvent):void {
        }

        private function onEnterFrame(e:Event):void {
            frames++;
            if (frames != 60) {
                return;
            }

            removeEventListener(Event.ENTER_FRAME, onEnterFrame);
            for each (var name:String in names) {
                trace(name + ": at soundComplete, " + atComplete[name]);
                trace(name + ": later, " + describe(channels[name]));
            }
        }
    }
}
