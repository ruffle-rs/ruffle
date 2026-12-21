package {
    import flash.display.SimpleButton;
    import flash.utils.getQualifiedClassName;

    // When traceConstructor is true, traces the properties before and after
    // the SimpleButton constructor. When setBeforeSuper is true, they are
    // changed before it runs.
    public class TracingButton extends SimpleButton {
        public static var traceConstructor:Boolean = true;
        public static var setBeforeSuper:Boolean = false;

        public function TracingButton() {
            var name:String = getQualifiedClassName(this);
            if (traceConstructor) {
                trace(name + " before super(): " + Test.describe(this));
            }
            if (setBeforeSuper) {
                enabled = false;
                useHandCursor = false;
                trackAsMenu = !trackAsMenu;
                trace(name + " changed before super(): " + Test.describe(this));
            }
            super();
            if (traceConstructor) {
                trace(name + " after super(): " + Test.describe(this));
            }
        }
    }
}
