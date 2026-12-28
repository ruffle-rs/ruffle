package {
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.events.EventDispatcher;
    import flash.events.GestureEvent;
    import flash.events.PressAndTapGestureEvent;
    import flash.events.TouchEvent;
    import flash.events.TransformGestureEvent;

    // Tests properties of touch and gesture events created by scripts.
    //
    // Every event is created with default and with custom constructor
    // arguments, and its properties are traced together with those of its clone.
    // Then, properties are set to values of various types.
    //
    // Stage coordinates are calculated from local coordinates and the target,
    // so events are dispatched to various targets, and local coordinates are
    // changed both during and after the dispatch.
    public class Test extends Sprite {
        private static const COMMON:Array = [
            "type", "bubbles", "cancelable", "eventPhase", "target", "localX", "localY",
            "stageX", "stageY", "ctrlKey", "altKey", "shiftKey", "commandKey", "controlKey"
        ];
        private static const GESTURE:Array = COMMON.concat("phase");
        private static const PROPERTIES:Object = {
            "GestureEvent": GESTURE,
            "PressAndTapGestureEvent": GESTURE.concat(
                "tapLocalX", "tapLocalY", "tapStageX", "tapStageY"
            ),
            "TransformGestureEvent": GESTURE.concat(
                "scaleX", "scaleY", "rotation", "offsetX", "offsetY", "velocity"
            ),
            "TouchEvent": COMMON.concat(
                "touchPointID", "isPrimaryTouchPoint", "sizeX", "sizeY", "pressure",
                "relatedObject", "isRelatedObjectInaccessible"
            )
        };
        private static const NAMES:Array = [
            "GestureEvent", "PressAndTapGestureEvent", "TransformGestureEvent", "TouchEvent"
        ];

        private static const READ_ONLY:Array = [
            "type", "bubbles", "cancelable", "eventPhase", "target",
            "stageX", "stageY", "tapStageX", "tapStageY"
        ];

        // Local coordinates and the stage coordinates calculated from them.
        private static const COORDINATES:Array = [
            "localX", "localY", "stageX", "stageY",
            "tapLocalX", "tapLocalY", "tapStageX", "tapStageY"
        ];

        public function Test() {
            for each (var name:String in NAMES) {
                testConstructor(name);
                testSetters(name);
                if (name != "TransformGestureEvent") {
                    // It inherits all coordinates from GestureEvent.
                    testStageCoordinates(name);
                }
                testUpdateAfterEvent(name);
            }
            trace("// Done");
        }

        private function testConstructor(name:String):void {
            for each (var kind:String in ["default", "custom", "custom with other modifiers"]) {
                trace("// " + name + ", arguments: " + kind);
                var event:Event = kind == "default" ? createDefault(name) : createCustom(name, kind == "custom");
                traceProperties(event, PROPERTIES[name]);

                trace("// " + name + ", clone");
                var clone:Event = event.clone();
                trace("same object: " + (clone == event));
                trace("class: " + Object(clone).constructor);
                traceProperties(clone, PROPERTIES[name]);

                trace("// " + name + ", toString");
                attempt("toString()", function():* {
                    return event.toString();
                });
            }
        }

        private function testSetters(name:String):void {
            trace("// " + name + ", setters");
            var values:Array = [
                1.5, -1, NaN, Infinity, 4294967296, true, null, undefined, "2", "text", this
            ];
            for each (var property:String in PROPERTIES[name]) {
                if (name != "GestureEvent" && name != "TouchEvent" && GESTURE.indexOf(property) >= 0) {
                    // Inherited from GestureEvent.
                    continue;
                }
                // A single value is enough for properties without a setter.
                var tested:Array = READ_ONLY.indexOf(property) >= 0 ? [5] : values;
                for each (var value:* in tested) {
                    var event:Event = createCustom(name);
                    attempt(property + " = " + describe(value), function():* {
                        event[property] = value;
                        return event[property];
                    });
                }
            }
        }

        private function testStageCoordinates(name:String):void {
            var parent:Sprite = new Sprite();
            parent.x = 100;
            parent.y = 200;
            parent.scaleX = 2;
            parent.scaleY = 0.5;

            var rotated:Sprite = new Sprite();
            rotated.name = "rotated";
            rotated.x = 10;
            rotated.y = 20;
            rotated.rotation = 90;
            parent.addChild(rotated);

            var flat:Sprite = new Sprite();
            flat.name = "flat";
            flat.x = 5;
            flat.y = 6;
            flat.scaleX = 0;
            parent.addChild(flat);

            for each (var onStage:Boolean in [false, true]) {
                if (onStage) {
                    addChild(parent);
                }
                for each (var target:EventDispatcher in [rotated, flat]) {
                    trace("// " + name + ", target " + Sprite(target).name + ", on stage: " + onStage);
                    dispatch(target, name);
                }
            }

            trace("// " + name + ", target removed from the stage after dispatching");
            var event:Event = createCustom(name);
            rotated.dispatchEvent(event);
            removeChild(parent);
            traceProperties(event, COORDINATES);

            trace("// " + name + ", target moved after dispatching");
            rotated.x += 50;
            rotated.rotation = 0;
            traceProperties(event, COORDINATES);

            trace("// " + name + ", clone of the dispatched event");
            traceProperties(event.clone(), COORDINATES);

            trace("// " + name + ", target is the stage");
            dispatch(stage, name);

            trace("// " + name + ", target isn't a display object");
            dispatch(new EventDispatcher(), name);
        }

        private function dispatch(target:EventDispatcher, name:String):void {
            var event:Event = createCustom(name);
            target.addEventListener(event.type, function(e:Event):void {
                target.removeEventListener(e.type, arguments.callee);
                trace("in the listener:");
                traceProperties(e, COORDINATES);
            });
            target.dispatchEvent(event);

            trace("after dispatching:");
            traceProperties(event, COORDINATES);

            for each (var x:Number in [0, -1.26, NaN, Infinity, 1e10]) {
                for each (var y:Number in [0, 3.33, NaN, -Infinity]) {
                    event["localX"] = x;
                    event["localY"] = y;
                    var line:String = "local " + x + ", " + y
                            + " -> stage " + event["stageX"] + ", " + event["stageY"];
                    if (event is PressAndTapGestureEvent) {
                        // Different values show which coordinates are used.
                        event["localX"] = 7;
                        event["localY"] = 8;
                        event["tapLocalX"] = x;
                        event["tapLocalY"] = y;
                        line += ", tap stage " + event["tapStageX"] + ", " + event["tapStageY"];
                    }
                    trace(line);
                }
            }
        }

        private function testUpdateAfterEvent(name:String):void {
            trace("// " + name + ", updateAfterEvent");
            var event:Event = createCustom(name);
            attempt("not dispatched", function():* {
                return event["updateAfterEvent"]();
            });
            addEventListener(event.type, function(e:Event):void {
                removeEventListener(e.type, arguments.callee);
                attempt("in the listener", function():* {
                    return e["updateAfterEvent"]();
                });
            });
            dispatchEvent(event);
        }

        private function createDefault(name:String):Event {
            switch (name) {
                case "GestureEvent": return new GestureEvent("a");
                case "PressAndTapGestureEvent": return new PressAndTapGestureEvent("a");
                case "TransformGestureEvent": return new TransformGestureEvent("a");
                default: return new TouchEvent("a");
            }
        }

        // Each modifier key has a different pair of values in both variants, so
        // that they can be told apart.
        private function createCustom(name:String, shift:Boolean = true):Event {
            var alt:Boolean = !shift;
            switch (name) {
                case "GestureEvent":
                    return new GestureEvent("b", false, true, "phase", 1.5, 2.5, true, alt, shift);
                case "PressAndTapGestureEvent":
                    return new PressAndTapGestureEvent(
                        "b", false, true, "phase", 1.5, 2.5, 3.5, 4.5, true, alt, shift
                    );
                case "TransformGestureEvent":
                    return new TransformGestureEvent(
                        "b", false, true, "phase", 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, true, alt, shift
                    );
                default:
                    return new TouchEvent(
                        "b", false, true, 3, true, 1.5, 2.5, 3.5, 4.5, 5.5, this, true, alt, shift
                    );
            }
        }

        private static function traceProperties(event:Event, properties:Array):void {
            for each (var property:String in properties) {
                if (property in event) {
                    attempt(property, function():* {
                        return event[property];
                    });
                } else if (properties != COORDINATES) {
                    trace(property + " is missing");
                }
            }
        }

        private static function attempt(label:String, callback:Function):void {
            try {
                trace(label + " -> " + describe(callback()));
            } catch (e:Error) {
                trace(label + " -> " + Object(e).constructor);
                trace(e.getStackTrace());
            }
        }

        private static function describe(value:*):String {
            return value is String ? "\"" + value + "\"" : String(value);
        }
    }
}
