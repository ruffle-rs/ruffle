package {
    import flash.display.DisplayObject;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.geom.Rectangle;

    [SWF(width="570", height="90", backgroundColor="#202020")]
    public class Test extends Sprite {
        private static const GRID:Rectangle = new Rectangle(10, 10, 10, 10);

        private var frames:Array = [[], []];

        public function Test() {
            var rescaled:Sprite = place(0, gridded(art(new Sprite())), 3);
            frames[0].push(function ():void { rescaled.scaleX = rescaled.scaleY = 2; });

            var revisited:Sprite = place(1, gridded(art(new Sprite())), 2);
            frames[0].push(function ():void { revisited.scaleX = revisited.scaleY = 2.5; });
            frames[1].push(function ():void { revisited.scaleX = revisited.scaleY = 2; });

            var redrawn:Sprite = place(2, gridded(art(new Sprite())), 2);
            frames[0].push(function ():void {
                redrawn.graphics.clear();
                mirroredArt(redrawn);
            });

            var cached:Sprite = place(3, art(new Sprite()), 2);
            cached.cacheAsBitmap = true;
            frames[0].push(function ():void { cached.scale9Grid = GRID; });

            var cleared:Sprite = place(4, gridded(art(new Sprite())), 2);
            frames[0].push(function ():void { cleared.scale9Grid = null; });

            var child:Shape = art(new Shape());
            var parent:Sprite = new Sprite();
            parent.addChild(child);
            place(5, gridded(parent), 2);
            frames[0].push(function ():void { child.x = -4; });

            var inner:Sprite = art(new Sprite());
            inner.scaleX = inner.scaleY = 2;
            var cachedParent:Sprite = new Sprite();
            cachedParent.addChild(inner);
            cachedParent.cacheAsBitmap = true;
            place(6, cachedParent, 1);
            frames[0].push(function ():void { inner.scale9Grid = GRID; });

            addEventListener(Event.ENTER_FRAME, step);
        }

        private function step(e:Event):void {
            for each (var change:Function in frames.shift()) {
                change();
            }
            if (frames.length == 0) {
                removeEventListener(Event.ENTER_FRAME, step);
            }
        }

        private function place(column:int, object:Sprite, scale:Number):Sprite {
            object.x = 10 + column * 80;
            object.y = 10;
            object.scaleX = object.scaleY = scale;
            addChild(object);
            return object;
        }

        private static function gridded(sprite:Sprite):Sprite {
            sprite.scale9Grid = GRID;
            return sprite;
        }

        // A 30x30 square with a 6x6 notch cut from its top left corner.
        private static function art(target:*):* {
            target.graphics.beginFill(0xD0D8E0);
            target.graphics.moveTo(6, 0);
            target.graphics.lineTo(30, 0);
            target.graphics.lineTo(30, 30);
            target.graphics.lineTo(0, 30);
            target.graphics.lineTo(0, 6);
            target.graphics.lineTo(6, 6);
            target.graphics.lineTo(6, 0);
            target.graphics.endFill();
            return target;
        }

        // The same square with the notch in its top right corner.
        private static function mirroredArt(target:*):* {
            target.graphics.beginFill(0xD0D8E0);
            target.graphics.moveTo(0, 0);
            target.graphics.lineTo(24, 0);
            target.graphics.lineTo(24, 6);
            target.graphics.lineTo(30, 6);
            target.graphics.lineTo(30, 30);
            target.graphics.lineTo(0, 30);
            target.graphics.lineTo(0, 0);
            target.graphics.endFill();
            return target;
        }
    }
}
