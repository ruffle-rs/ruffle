package {
    import flash.display.Sprite;
    import flash.media.SoundTransform;

    // A sound at full volume, played with a volume of 0.25.
    public class Test extends Sprite {
        public function Test() {
            new Tone().play(0, 10000, new SoundTransform(0.25));
            trace("playing");
        }
    }
}
