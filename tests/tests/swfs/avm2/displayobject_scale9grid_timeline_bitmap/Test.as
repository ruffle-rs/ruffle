package {
    import flash.display.Bitmap;
    import flash.display.DisplayObject;
    import flash.display.Loader;
    import flash.display.MovieClip;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.geom.Rectangle;
    import flash.net.URLRequest;

    public class Test extends MovieClip {
        public function Test() {
            load(["swf11.swf", "swf12.swf"]);
        }

        // Each SWF holds a 60x60 Bitmap placed on its root's timeline at x = 8, and a Bitmap
        // subclass LinkedBitmap linked to the same image.
        private static function load(urls:Array):void {
            if (urls.length == 0) {
                return;
            }
            var url:String = urls.shift();
            var loader:Loader = new Loader();
            loader.contentLoaderInfo.addEventListener(Event.COMPLETE, function(e:Event):void {
                var root:MovieClip = MovieClip(loader.content);
                var timeline:DisplayObject = root.getChildAt(0);
                trace(url + ": " + timeline + " at x=" + timeline.x);
                tryBoth(url + ", on its root", root);

                var holder:Sprite = new Sprite();
                holder.addChild(timeline);
                tryBoth(url + ", moved into a new Sprite", holder);

                var linkedClass:Class = Class(loader.contentLoaderInfo.applicationDomain.getDefinition("LinkedBitmap"));
                var linked:Bitmap = new linkedClass();
                linked.x = 8;
                var linkedHolder:Sprite = new Sprite();
                linkedHolder.addChild(linked);
                trace(url + ": " + linked + " at x=" + linked.x);
                tryBoth(url + ", new LinkedBitmap in a new Sprite", linkedHolder);
                load(urls);
            });
            loader.load(new URLRequest(url));
        }

        private static function tryBoth(name:String, target:*):void {
            trySetGrid(name + ", grid in its own coordinates", target, new Rectangle(1, 20, 2, 2));
            trySetGrid(name + ", grid where it is drawn", target, new Rectangle(65, 20, 2, 2));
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
