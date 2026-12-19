package {
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.geom.Matrix;
    import flash.geom.Rectangle;
    import flash.system.fscommand;
    import flash.text.TextField;
    import flash.text.TextFieldAutoSize;

    public class Test extends Sprite {
        private var auto:TextField;
        private var fixed:TextField;
        private var setW:TextField;
        private var setH:TextField;
        private var rot:TextField;
        private var scaled:TextField;
        private var big:TextField;
        private var zero:TextField;
        private var skew:TextField;
        private var lazy:Array = [];
        private var spr:Sprite;
        private var shp:Shape;
        private var frame:int = 0;

        public function Test() {
            auto = field(true);
            fixed = field(false);
            setW = field(false);
            setH = field(false);
            rot = field(false);
            rot.rotation = 30;
            scaled = field(false);
            scaled.scaleX = 2;
            scaled.scaleY = 0.5;
            big = field(false);
            zero = field(false);
            skew = field(false);
            skew.transform.matrix = new Matrix(1, 0.5, 0.3, 1, 0, 0);

            spr = new Sprite();
            spr.graphics.beginFill(0xFF0000);
            spr.graphics.drawRect(0, 0, 200, 100);
            addChild(spr);
            shp = new Shape();
            shp.graphics.beginFill(0x00FF00);
            shp.graphics.drawRect(0, 0, 200, 100);
            addChild(shp);

            for each (var o:Object in [auto, fixed, setW, setH, rot, scaled, spr, shp]) {
                o.scrollRect = new Rectangle(5, 5, 50, 20);
            }
            big.scrollRect = new Rectangle(0, 0, 300, 150);
            zero.scrollRect = new Rectangle(0, 0, 0, 0);
            skew.scrollRect = new Rectangle(0, 0, 50, 20);
            for (var i:int = 0; i < 3; i++) {
                var tf:TextField = new TextField();
                tf.width = 100;
                tf.height = 20;
                tf.scrollRect = new Rectangle(0, 0, 50, 20);
                addChild(tf);
                lazy.push(tf);
            }

            trace("// same frame, before a render");
            // The autosized size depends on the device font, so only check it is the text size.
            trace("auto is the text size: " + (auto.width == auto.textWidth + 4 && auto.height == auto.textHeight + 4));
            dumpAll(false);
            addEventListener(Event.ENTER_FRAME, onFrame);
        }

        private function field(autoSize:Boolean):TextField {
            var tf:TextField = new TextField();
            tf.multiline = true;
            if (autoSize) {
                tf.autoSize = TextFieldAutoSize.LEFT;
            } else {
                tf.width = 200;
                tf.height = 100;
            }
            tf.text = "line one is long enough\nline two\nline three\nline four";
            addChild(tf);
            return tf;
        }

        private function size(name:String, o:Object):void {
            trace(name + ": " + o.width + " x " + o.height);
        }

        private function dump(name:String, o:Object):void {
            size(name, o);
            trace("  scaleX/Y: " + o.scaleX + " " + o.scaleY);
            trace("  getBounds(parent): " + o.getBounds(this));
            trace("  getRect(parent): " + o.getRect(this));
            trace("  getBounds(self): " + o.getBounds(o));
        }

        private function dumpAll(withAuto:Boolean = true):void {
            if (withAuto) {
                dump("auto", auto);
            }
            dump("fixed", fixed);
            // Only the size: getBounds(parent) is covered by displayobject_scrollrect_bounds.
            size("rot", rot);
            trace("  getBounds(self): " + rot.getBounds(rot));
            dump("scaled", scaled);
            dump("big", big);
            dump("zero", zero);
            dump("skew", skew);
            dump("spr", spr);
            dump("shp", shp);
        }

        private function onFrame(e:Event):void {
            frame++;
            if (frame == 1) {
                trace("// frame 1, after a render");
                dumpAll();

                trace("// setters while scrollRect is set");
                setW.width = 100;
                dump("setW after width = 100", setW);
                setH.height = 40;
                dump("setH after height = 40", setH);
                spr.width = 100;
                dump("spr after width = 100", spr);

                trace("// text change while scrollRect is set");
                auto.text = "short";
                size("auto after text change", auto);

                // The autosize bounds are applied lazily; reading width or height
                // while the scrollRect is set doesn't apply them.
                trace("// autoSize, width/height read, wordWrap, scrollRect removed");
                for (var i:int = 0; i < 3; i++) {
                    var tf:TextField = lazy[i];
                    tf.autoSize = TextFieldAutoSize.CENTER;
                    if (i == 1) size("lazy read width", tf);
                    if (i == 2) size("lazy read height", tf);
                    tf.wordWrap = true;
                    tf.scrollRect = null;
                }

                trace("// scrollRect changed to 80x30");
                fixed.scrollRect = new Rectangle(0, 0, 80, 30);
                size("fixed", fixed);
            } else if (frame == 2) {
                trace("// frame 2");
                dump("setW", setW);
                dump("setH", setH);
                dump("spr", spr);
                size("auto", auto);
                size("fixed", fixed);
                for (var j:int = 0; j < 3; j++) {
                    var l:TextField = lazy[j];
                    trace("lazy " + j + ": " + l.x + " " + l.y + " " + l.width + " x " + l.height);
                }

                trace("// scrollRect removed");
                fixed.scrollRect = null;
                size("fixed", fixed);
            } else if (frame == 3) {
                trace("// frame 3");
                size("fixed", fixed);
                setW.scrollRect = null;
                setH.scrollRect = null;
            } else if (frame == 4) {
                trace("// frame 4, setW/setH scrollRect removed");
                dump("setW", setW);
                dump("setH", setH);
                removeEventListener(Event.ENTER_FRAME, onFrame);
                fscommand("quit");
            }
        }
    }
}
