package {
    import flash.display.MovieClip;
    import flash.display.Sprite;

    // Covers buttonMode, useHandCursor and hitArea of Sprite, MovieClip, the
    // root and a Sprite subclass. Every property is toggled on its own, with
    // all of them traced after each change. hitArea is assigned the same
    // sprite from several sprites, the sprite itself, a MovieClip, a Sprite
    // subclass, the root and null.
    public class Test extends MovieClip {
        private static var names:Array = [];
        private static var objects:Array = [];

        public function Test() {
            var sprite:Sprite = named(new Sprite(), "sprite");
            var clip:MovieClip = named(new MovieClip(), "clip");
            named(this, "root");

            trace("// defaults");
            dump(sprite);
            dump(clip);
            dump(this);
            HitSprite.traceConstructor = true;
            new HitSprite();

            trace("// changed before super()");
            HitSprite.setBeforeSuper = true;
            HitSprite.hitAreaBeforeSuper = named(new Sprite(), "hitBeforeSuper");
            new HitSprite();
            HitSprite.setBeforeSuper = false;
            HitSprite.traceConstructor = false;

            trace("// toggling");
            toggle(sprite, "buttonMode");
            toggle(sprite, "useHandCursor");
            toggle(clip, "buttonMode");
            toggle(clip, "useHandCursor");

            trace("// hitArea");
            var a:Sprite = named(new Sprite(), "a");
            var b:Sprite = named(new Sprite(), "b");
            var hit:Sprite = named(new Sprite(), "hit");
            var hitClip:MovieClip = named(new MovieClip(), "hitClip");
            dumpHitArea("initial", [a, b, hit]);

            a.hitArea = hit;
            dumpHitArea("a.hitArea = hit", [a, b, hit]);

            b.hitArea = hit;
            dumpHitArea("b.hitArea = hit", [a, b, hit]);

            a.hitArea = hitClip;
            dumpHitArea("a.hitArea = hitClip", [a, b, hit, hitClip]);

            a.hitArea = a;
            dumpHitArea("a.hitArea = a", [a, b, hit, hitClip]);

            hit.hitArea = a;
            dumpHitArea("hit.hitArea = a", [a, b, hit]);

            var hitSprite:HitSprite = named(new HitSprite(), "hitSprite");
            a.hitArea = hitSprite;
            dumpHitArea("a.hitArea = hitSprite", [a, hitSprite]);

            a.hitArea = this;
            dumpHitArea("a.hitArea = root", [a, this]);

            a.hitArea = null;
            b.hitArea = null;
            dumpHitArea("a.hitArea = b.hitArea = null", [a, b, hit, hitClip]);

            trace("// hitArea of an object on the display list");
            addChild(a);
            a.addChild(hit);
            a.hitArea = hit;
            removeChild(a);
            dumpHitArea("after removing a", [a, hit]);
            a.removeChild(hit);
            dumpHitArea("after removing hit", [a, hit]);
        }

        private static function named(object:*, name:String):* {
            names.push(name);
            objects.push(object);
            return object;
        }

        private static function nameOf(object:*):String {
            var index:int = objects.indexOf(object);
            return index >= 0 ? names[index] : String(object);
        }

        private function toggle(object:Sprite, property:String):void {
            var original:Boolean = object[property];
            object[property] = !original;
            trace(nameOf(object) + "." + property + " = " + !original);
            dump(object);
            object[property] = original;
            trace(nameOf(object) + "." + property + " = " + original);
            dump(object);
        }

        private function dump(object:Sprite):void {
            trace("  " + nameOf(object) + ": " + describe(object));
        }

        public static function describe(object:Sprite):String {
            return "buttonMode=" + object.buttonMode +
                " useHandCursor=" + object.useHandCursor +
                " hitArea=" + nameOf(object.hitArea);
        }

        private function dumpHitArea(title:String, sprites:Array):void {
            trace(title);
            for each (var object:Sprite in sprites) {
                trace("  " + nameOf(object) +
                      ": hitArea=" + nameOf(object.hitArea));
            }
        }
    }
}
