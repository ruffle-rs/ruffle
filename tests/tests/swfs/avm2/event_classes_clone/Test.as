package {
    import flash.display.BitmapData;
    import flash.display.Sprite;
    import flash.events.*;
    import flash.utils.ByteArray;
    import flash.utils.describeType;
    import flash.utils.getQualifiedClassName;

    // Tests toString and clone of native event classes, created with a value
    // for each argument of the constructor, and of their subclasses. Tests
    // formatToString as well.
    public class Test extends Sprite {
        public function Test() {
            var sprite:Sprite = new Sprite();
            var bytes:ByteArray = new ByteArray();
            var error:Error = new Error("message", 12);
            var bitmap:BitmapData = new BitmapData(1, 1);

            test(function():Event { return new AccelerometerEvent("type", true, true, 1.5, 2.5, 3.5, 4.5); });
            test(function():Event { return new ActivityEvent("type", true, true, true); });
            test(function():Event { return new AsyncErrorEvent("type", true, true, "text", error); });
            test(function():Event { return new AudioOutputChangeEvent("type", true, true, "reason"); });
            test(function():Event { return new ContextMenuEvent("type", true, true, sprite, sprite); });
            test(function():Event { return new DataEvent("type", true, true, "data"); });
            test(function():Event { return new ErrorEvent("type", true, true, "text", 34); });
            test(function():Event { return new Event("type", true, true); });
            test(function():Event { return new FocusEvent("type", true, true, sprite, true, 56); });
            test(function():Event { return new FullScreenEvent("type", true, true, true, true); });
            test(function():Event { return new GameInputEvent("type", true, true, null); });
            test(function():Event {
                return new GestureEvent("type", true, true, "phase", 1.5, 2.5, true, true, true);
            });
            test(function():Event { return new HTTPStatusEvent("type", true, true, 404, true); });
            test(function():Event { return new IMEEvent("type", true, true, "text", null); });
            test(function():Event { return new IOErrorEvent("type", true, true, "text", 78); });
            test(function():Event { return new KeyboardEvent("type", true, true, 65, 66, 2, true, true, true); });
            test(function():Event {
                return new MouseEvent("type", true, true, 1.5, 2.5, sprite, true, true, true, true, -3);
            });
            test(function():Event { return new NetDataEvent("type", true, true, 1.5, {}); });
            test(function():Event { return new NetMonitorEvent("type", true, true, null); });
            test(function():Event { return new NetStatusEvent("type", true, true, {code: "code"}); });
            test(function():Event { return new OutputProgressEvent("type", true, true, 1.5, 2.5); });
            test(function():Event {
                return new PressAndTapGestureEvent("type", true, true, "phase", 1.5, 2.5, 3.5, 4.5, true, true, true);
            });
            test(function():Event { return new ProgressEvent("type", true, true, 1.5, 2.5); });
            test(function():Event { return new SampleDataEvent("type", true, true, 1.5, bytes); });
            test(function():Event { return new SecurityErrorEvent("type", true, true, "text", 90); });
            test(function():Event { return new ShaderEvent("type", true, true, bitmap, bytes, new <Number>[1]); });
            test(function():Event { return new SoftKeyboardEvent("type", true, true, sprite, "triggerType"); });
            test(function():Event { return new StageVideoAvailabilityEvent("type", true, true, "availability"); });
            test(function():Event { return new StageVideoEvent("type", true, true, "status", "colorSpace"); });
            test(function():Event { return new StatusEvent("type", true, true, "code", "level"); });
            test(function():Event { return new SyncEvent("type", true, true, [1, 2]); });
            test(function():Event { return new TextEvent("type", true, true, "text"); });
            test(function():Event { return new ThrottleEvent("type", true, true, "state", 1.5); });
            test(function():Event { return new TimerEvent("type", true, true); });
            test(function():Event {
                return new TouchEvent("type", true, true, 12, true, 1.5, 2.5, 3.5, 4.5, 5.5, sprite, true, true, true);
            });
            test(function():Event {
                return new TransformGestureEvent("type", true, true, "phase", 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, true, true, true);
            });
            test(function():Event { return new UncaughtErrorEvent("type", true, true, error); });
            test(function():Event { return new VideoEvent("type", true, true, "status"); });
            test(function():Event { return new VideoTextureEvent("type", true, true, "status", "colorSpace"); });

            trace("// subclasses");
            for each (var event:Event in [
                new SubEvent("type"), new SubMouseEvent("type"), new SubTextEvent("type"), new SubProgressEvent("type")
            ]) {
                traceEvent("event", event);
                traceEvent("clone", event.clone());
            }

            trace("// formatToString");
            event = new MouseEvent("type");
            run(function():* { return event.formatToString("Name"); });
            run(function():* { return event.formatToString("Name", "type", "localX", "altKey", "target"); });
            run(function():* { return event.formatToString("Name", "missing"); });
            run(function():* { return event.formatToString("Name", "clone"); });
            run(function():* { return event.formatToString("Name", null); });
            run(function():* { return event.formatToString("Name", 1); });
            run(function():* { return event.formatToString(null); });
            run(function():* { return event.formatToString(null, "type"); });
            run(function():* { return event.formatToString(""); });
        }

        private function test(callback:Function):void {
            try {
                var event:Event = callback();
                trace("// " + getQualifiedClassName(event));
                traceEvent("event", event);
                var clone:Event = event.clone();
                traceEvent("clone", clone);
                compare(event, clone);
            } catch (e:Error) {
                trace(Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
        }

        private function traceEvent(name:String, event:Event):void {
            trace(name + ": " + getQualifiedClassName(event) + " " + event);
        }

        // Traces properties which hold objects or have a different value in the
        // clone.
        private function compare(event:Event, clone:Event):void {
            var type:XML = describeType(event);
            var names:Array = [];
            for each (var property:XML in type.accessor.(@access != "writeonly") + type.variable) {
                names.push(String(property.@name));
            }
            for each (var name:String in names.sort()) {
                var value:* = event[name];
                if (!(name in clone)) {
                    trace("  " + name + ": missing in the clone");
                } else if (value is Object && typeof value == "object") {
                    trace("  " + name + ": same object: " + (clone[name] === value));
                } else if (String(clone[name]) != String(value)) {
                    trace("  " + name + ": " + value + ", clone: " + clone[name]);
                }
            }
        }

        private function run(callback:Function):void {
            try {
                trace(callback());
            } catch (e:Error) {
                trace(Object(e).constructor);
                trace("  " + e.getStackTrace());
            }
        }
    }
}

import flash.events.*;

class SubEvent extends Event {
    public function SubEvent(type:String) {
        super(type);
    }
}

class SubMouseEvent extends MouseEvent {
    public function SubMouseEvent(type:String) {
        super(type);
    }
}

class SubTextEvent extends TextEvent {
    public function SubTextEvent(type:String) {
        super(type);
    }

    override public function toString():String {
        return "[overridden " + super.toString() + "]";
    }
}

class SubProgressEvent extends ProgressEvent {
    public var extra:int = 5;

    public function SubProgressEvent(type:String) {
        super(type);
    }

    override public function clone():Event {
        return new SubProgressEvent(type);
    }

    override public function toString():String {
        return formatToString("SubProgressEvent", "type", "extra", "bytesTotal");
    }
}
