package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.media.Sound;
    import flash.media.SoundChannel;
    import flash.media.SoundTransform;

    // SoundChannel.soundTransform once the sound is over: the channel keeps
    // the transform it had, whether the sound played to its end or was stopped,
    // and a transform set after that is kept too.
    public class Test extends Sprite {
        private var frames:int = 0;
        private var channels:Object = {};
        private var names:Array = [];
        private var atComplete:Object = {};

        public function Test() {
            var sound:Sound = new Silence();

            play(sound, "default", null);
            play(sound, "given to play", new SoundTransform(0.25, -0.5));
            play(sound, "set while playing", null);
            channels["set while playing"].soundTransform = new SoundTransform(0.75, 0.5);
            play(sound, "given to play, then set", new SoundTransform(0.25, -0.5));
            channels["given to play, then set"].soundTransform = new SoundTransform(2, 1);
            play(sound, "set after the end", new SoundTransform(0.25, -0.5));

            var stopped:SoundChannel = sound.play(0, 0, new SoundTransform(0.5, 0.25));
            stopped.stop();
            trace("stopped: " + describe(stopped.soundTransform));
            stopped.soundTransform = new SoundTransform(0.125, -1);
            trace("stopped, then set: " + describe(stopped.soundTransform));

            addEventListener(Event.ENTER_FRAME, onEnterFrame);
        }

        private function describe(transform:SoundTransform):String {
            return "volume " + transform.volume + ", pan " + transform.pan;
        }

        private function play(sound:Sound, name:String, transform:SoundTransform):void {
            var channel:SoundChannel = sound.play(0, 0, transform);
            channels[name] = channel;
            names.push(name);
            trace(name + ": playing, " + describe(channel.soundTransform));
            // The order the channels complete in isn't the order they were
            // started in, so what they report is kept until the end.
            channel.addEventListener(Event.SOUND_COMPLETE, function(e:Event):void {
                atComplete[name] = describe(channel.soundTransform);
                if (name == "set after the end") {
                    channel.soundTransform = new SoundTransform(0.5, 0.5);
                    atComplete[name] += "; once set, " + describe(channel.soundTransform);
                }
            });
        }

        private function onEnterFrame(e:Event):void {
            frames++;
            if (frames != 120) {
                return;
            }

            removeEventListener(Event.ENTER_FRAME, onEnterFrame);
            for each (var name:String in names) {
                trace(name + ": at soundComplete, " + atComplete[name]);
                trace(name + ": later, " + describe(channels[name].soundTransform));
            }
            trace("done");
        }
    }
}
