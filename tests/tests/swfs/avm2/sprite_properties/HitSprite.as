package {
    import flash.display.Sprite;

    // When traceConstructor is true, traces the properties before and after
    // the Sprite constructor. When setBeforeSuper is true, they are changed
    // before it runs.
    public class HitSprite extends Sprite {
        public static var traceConstructor:Boolean = false;
        public static var setBeforeSuper:Boolean = false;
        public static var hitAreaBeforeSuper:Sprite;

        public function HitSprite() {
            if (traceConstructor) {
                trace("HitSprite before super(): " + Test.describe(this));
            }
            if (setBeforeSuper) {
                buttonMode = true;
                useHandCursor = false;
                hitArea = hitAreaBeforeSuper;
                trace("HitSprite changed before super(): " + Test.describe(this));
            }
            super();
            if (traceConstructor) {
                trace("HitSprite after super(): " + Test.describe(this));
            }
        }
    }
}
