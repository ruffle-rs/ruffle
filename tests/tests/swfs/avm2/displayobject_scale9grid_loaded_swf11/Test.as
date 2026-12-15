package {
    import flash.display.Loader;
    import flash.display.MovieClip;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.geom.Rectangle;
    import flash.net.URLRequest;

    public class Test extends MovieClip {
        public function Test() {
            var loader:Loader = new Loader();
            loader.contentLoaderInfo.addEventListener(Event.COMPLETE, function(e:Event):void {
                // A shape made here, inside the root of an SWF 11 movie.
                var root:MovieClip = MovieClip(loader.content);
                var shape:Shape = new Shape();
                shape.graphics.beginFill(0x3366CC);
                shape.graphics.drawRect(0, 0, 60, 60);
                shape.x = 100;
                root.addChild(shape);
                trySetGrid("grid where it is drawn", root, new Rectangle(120, 20, 20, 20));
                trySetGrid("grid in its own coordinates", root, new Rectangle(20, 20, 20, 20));

                root.removeChild(shape);
                var sprite:Sprite = new Sprite();
                sprite.graphics.beginFill(0x3366CC);
                sprite.graphics.drawRect(0, 0, 60, 60);
                sprite.x = 100;
                root.addChild(sprite);
                trySetGrid("sprite, grid where it is drawn", root, new Rectangle(120, 20, 20, 20));
                trySetGrid("sprite, grid in its own coordinates", root, new Rectangle(20, 20, 20, 20));
            });
            loader.load(new URLRequest("loaded.swf"));
        }

        private static function trySetGrid(name:String, target:*, grid:Rectangle):void {
            try {
                target.scale9Grid = grid;
                trace(name + ": " + target.scale9Grid);
            } catch (e:Error) {
                trace(name + ": " + e.name + " " + e.errorID + ", kept " + target.scale9Grid);
            }
        }
    }
}
