package {
    import flash.display.Sprite;
    import flash.media.Sound;
    import flash.media.SoundMixer;
    import flash.media.SoundTransform;
    import flash.utils.ByteArray;
    import flash.utils.setTimeout;

    public class Test extends Sprite {
        // Every sample of these sounds is 0.75 or -0.75. The left channel of
        // `opposite` is 0.75, the right one is -0.75.
        private var positive:Sound = new PositiveSound();
        private var negative:Sound = new NegativeSound();
        private var opposite:Sound = new OppositeSound();

        private var cases:Array = [
            testOneSound,
            testTwoPositive,
            testTwoNegative,
            testNegativeLast,
            testNegativeFirst,
            testVolume,
            testVolumeAndNegative,
            testChannelsToLeft,
            testChannelsToLeftAndNegative,
            testOppositeToLeft,
            testAmplifiedOppositeToLeft,
            testMixerVolume,
            testMixerVolumeAndVolume
        ];

        public function Test() {
            runNextCase();
        }

        private function runNextCase():void {
            SoundMixer.stopAll();
            SoundMixer.soundTransform = new SoundTransform();

            if (cases.length == 0) {
                trace("// Done");

                return;
            }

            var testCase:Function = cases.shift();
            testCase();
            setTimeout(measure, 500);
        }

        private function measure():void {
            var samples:ByteArray = new ByteArray();
            SoundMixer.computeSpectrum(samples);
            trace("Left: " + readChannel(samples));
            trace("Right: " + readChannel(samples));

            runNextCase();
        }

        // Returns the distinct values in the next 256 samples.
        private function readChannel(samples:ByteArray):String {
            var values:Array = [];

            for (var i:int = 0; i < 256; i++) {
                var value:String = samples.readFloat().toFixed(2);

                if (values.indexOf(value) == -1) {
                    values.push(value);
                }
            }

            return values.join(", ");
        }

        private function play(sound:Sound, transform:SoundTransform = null):void {
            sound.play(0, int.MAX_VALUE, transform);
        }

        private function channelsToLeft(leftToLeft:Number = 1):SoundTransform {
            var transform:SoundTransform = new SoundTransform();
            transform.leftToLeft = leftToLeft;
            transform.rightToLeft = 1;

            return transform;
        }

        private function testOneSound():void {
            trace("// 0.75");
            play(positive);
        }

        private function testTwoPositive():void {
            trace("// 0.75 + 0.75");
            play(positive);
            play(positive);
        }

        private function testTwoNegative():void {
            trace("// -0.75 - 0.75");
            play(negative);
            play(negative);
        }

        private function testNegativeLast():void {
            trace("// 0.75 + 0.75 - 0.75");
            play(positive);
            play(positive);
            play(negative);
        }

        private function testNegativeFirst():void {
            trace("// -0.75 + 0.75 + 0.75");
            play(negative);
            play(positive);
            play(positive);
        }

        private function testVolume():void {
            trace("// 0.75, volume 2");
            play(positive, new SoundTransform(2));
        }

        private function testVolumeAndNegative():void {
            trace("// 0.75, volume 2; -0.75");
            play(positive, new SoundTransform(2));
            play(negative);
        }

        private function testChannelsToLeft():void {
            trace("// 0.75, both channels to left");
            play(positive, channelsToLeft());
        }

        private function testChannelsToLeftAndNegative():void {
            trace("// 0.75, both channels to left; -0.75");
            play(positive, channelsToLeft());
            play(negative);
        }

        private function testOppositeToLeft():void {
            trace("// 0.75 and -0.75, both channels to left");
            play(opposite, channelsToLeft());
        }

        private function testAmplifiedOppositeToLeft():void {
            trace("// 0.75 * 2 and -0.75, both channels to left");
            play(opposite, channelsToLeft(2));
        }

        private function testMixerVolume():void {
            trace("// 0.75 + 0.75, mixer volume 0.5");
            SoundMixer.soundTransform = new SoundTransform(0.5);
            play(positive);
            play(positive);
        }

        private function testMixerVolumeAndVolume():void {
            trace("// 0.75, volume 2, mixer volume 0.5");
            SoundMixer.soundTransform = new SoundTransform(0.5);
            play(positive, new SoundTransform(2));
        }
    }
}
