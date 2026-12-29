package {
    import flash.display.DisplayObject;
    import flash.display.DisplayObjectContainer;
    import flash.display.MovieClip;
    import flash.display.SimpleButton;
    import flash.events.Event;
    import flash.geom.Point;
    import flash.utils.getQualifiedClassName;

    // Tests frames made of unusual tags: old versions of tags, and tags which
    // refer to missing characters, characters of other types or unusual depths.
    // The tags are defined in test.swfasm. Traces the display list in every
    // frame.
    public dynamic class Test extends MovieClip {
        private static const NAMES:Array = [
            "PlaceObject",
            "PlaceObject on an occupied depth",
            "RemoveObject",
            "RemoveObject of another character",
            "RemoveObject of an empty depth",
            "PlaceObject2 of an unknown character",
            "PlaceObject2 that moves to an unknown character",
            "PlaceObject2 that moves an empty depth",
            "PlaceObject2 that moves an empty depth to a character",
            "PlaceObject2 that moves to another character",
            "PlaceObject2 that moves to a shape",
            "Depths 0 and 65535",
            "Removed depths 0 and 65535",
            "Names",
            "Clip depths that do not cover other depths",
            "Clip depth that covers another depth",
            "Tags that refer to unknown characters",
            "Tags that refer to characters of another type",
            "DefineButton2 with color transforms",
            "DefineButton with color transforms",
            "Redefined characters",
            "Sprite without frames",
            "Sprite with fewer frames than declared",
            "Sprite with more frames than declared"
        ];

        public function Test() {
            addEventListener(Event.EXIT_FRAME, onExitFrame);
        }

        private function onExitFrame(event:Event):void {
            trace("// " + NAMES[currentFrame - 1]);
            trace("frame: " + currentFrame + ", size: " + width + ", " + height);
            describe(this, "  ");
            for each (var x:int in [2, 7, 12]) {
                trace("objects at " + x + ": " + objectsAt(x));
            }
            if (currentFrame == totalFrames) {
                stop();
                removeEventListener(Event.EXIT_FRAME, onExitFrame);
            }
        }

        private function objectsAt(x:int):String {
            return getObjectsUnderPoint(new Point(x, 5)).map(function(object:DisplayObject, ...rest):String {
                return (object.parent ? nameOf(object.parent) : "null") + "/" + nameOf(object);
            }).join(", ");
        }

        // Default names contain a number which isn't relevant to this test.
        private function nameOf(object:DisplayObject):String {
            return object.name.replace(/^instance\d+$/, "(default)");
        }

        private function describe(container:DisplayObjectContainer, indent:String):void {
            for (var i:int = 0; i < container.numChildren; i++) {
                var child:DisplayObject = container.getChildAt(i);
                describeObject(String(i), child, container, indent);
            }
        }

        private function describeObject(label:String, child:DisplayObject, container:DisplayObjectContainer, indent:String):void {
            if (child == null) {
                trace(indent + label + ": null");
                return;
            }
            var name:String = nameOf(child);
            trace(indent + label + ": " + getQualifiedClassName(child) + ", name: '" + name + "'"
                + ", property: " + (container != null && name in container && container[name] == child)
                + ", position: " + child.x + ", " + child.y
                + ", size: " + child.width + ", " + child.height
                + ", frames: " + (child is MovieClip ? MovieClip(child).currentFrame + "/" + MovieClip(child).totalFrames : "-")
                + ", color: " + child.transform.colorTransform.redMultiplier + ", " + child.transform.colorTransform.greenOffset
                + ", mask: " + (child.mask != null) + ", grid: " + child.scale9Grid);
            if (indent.length < 6 && child is DisplayObjectContainer) {
                describe(DisplayObjectContainer(child), indent + "  ");
            }
            if (child is SimpleButton) {
                for each (var state:String in ["upState", "overState", "downState", "hitTestState"]) {
                    describeObject(state, child[state], null, indent + "  ");
                }
            }
        }
    }
}
