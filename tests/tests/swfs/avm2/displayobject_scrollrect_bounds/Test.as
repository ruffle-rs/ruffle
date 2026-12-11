package {
    import flash.display.DisplayObject;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.geom.Rectangle;
    import flash.system.fscommand;
    import flash.text.TextField;

    // Bounds of objects with a negative-size or rotated scrollRect.
    public class Test extends Sprite {
        private var tfNeg:TextField;
        private var sprNeg:Sprite;
        private var tfRot:TextField;
        private var sprRot:Sprite;
        private var tfMixed:TextField;
        private var sprMixed:Sprite;

        public function Test() {
            tfNeg = field();
            sprNeg = box();
            tfRot = field();
            sprRot = box();
            tfRot.rotation = 30;
            sprRot.rotation = 30;
            tfMixed = field();
            sprMixed = box();
            tfMixed.rotation = 30;
            sprMixed.rotation = 30;

            // A negative size: Flash Player reports 0 x 0.
            tfNeg.scrollRect = new Rectangle(0, 0, -30, -10);
            sprNeg.scrollRect = new Rectangle(0, 0, -30, -10);
            // Rotated, with an offset scrollRect.
            tfRot.scrollRect = new Rectangle(5, 5, 50, 20);
            sprRot.scrollRect = new Rectangle(5, 5, 50, 20);
            // Both: rotated, with an offset negative-size scrollRect.
            tfMixed.scrollRect = new Rectangle(5, 5, -30, -10);
            sprMixed.scrollRect = new Rectangle(5, 5, -30, -10);

            addEventListener(Event.ENTER_FRAME, onFrame);
        }

        private function field():TextField {
            var tf:TextField = new TextField();
            tf.width = 200;
            tf.height = 100;
            tf.text = "abc";
            addChild(tf);
            return tf;
        }

        private function box():Sprite {
            var s:Sprite = new Sprite();
            s.graphics.beginFill(0xFF0000);
            s.graphics.drawRect(0, 0, 200, 100);
            addChild(s);
            return s;
        }

        private function dump(name:String, o:DisplayObject):void {
            trace(name + ": " + o.width + " x " + o.height);
            trace("  getBounds(parent): " + o.getBounds(this));
            trace("  getRect(parent): " + o.getRect(this));
            trace("  getBounds(self): " + o.getBounds(o));
        }

        private function onFrame(e:Event):void {
            // The scrollRect takes effect once a frame has been rendered.
            removeEventListener(Event.ENTER_FRAME, onFrame);
            dump("tfNeg", tfNeg);
            dump("sprNeg", sprNeg);
            dump("tfRot", tfRot);
            dump("sprRot", sprRot);
            dump("tfMixed", tfMixed);
            dump("sprMixed", sprMixed);
            fscommand("quit");
        }
    }
}
