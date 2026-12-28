package {
    import flash.display.Sprite;
    import flash.geom.PerspectiveProjection;
    import flash.geom.Point;

    // Tests setting properties of PerspectiveProjection to values which are
    // out of range, near the limits, or not numbers.
    //
    // Every value is assigned to a projection which already has custom values,
    // so that values which are ignored can be told apart from those which
    // reset the projection. The projection is either standalone, or it belongs
    // to a display object. In the latter case it's also read again from the
    // display object.
    public class Test extends Sprite {
        private const values:Array = [
            0, -0.0, 1e-300, 1e-10, 0.001, 0.01, 1, 90, 179, 179.99, 179.9999999, 180, 180.0001, 360,
            -1e-10, -1, -90, -180, 1e10, 1e39, Number.MAX_VALUE, NaN, Infinity, -Infinity,
            null, undefined, true, "90", "text", "", new Noisy(45)
        ];

        private var sprite:Sprite;

        public function Test() {
            for each (var attached:Boolean in [false, true]) {
                testNumbers(attached);
                testCenter(attached);
            }
            testCenterReference();
            trace("// Done");
        }

        private function testNumbers(attached:Boolean):void {
            for each (var property:String in ["fieldOfView", "focalLength"]) {
                trace("// " + property + ", attached: " + attached);
                // Fewer values are enough to check that a display object is
                // updated, or left unchanged after an error.
                for each (var value:* in attached ? [0.001, 1, 90, 180, -1, NaN] : values) {
                    var projection:PerspectiveProjection = create(attached);
                    assign(projection, property, value);
                }
            }
        }

        private function testCenter(attached:Boolean):void {
            trace("// projectionCenter, attached: " + attached);
            var subclassed:Point = new NoisyPoint(5, 6);
            var centers:Array = [
                null, undefined, new Point(), new Point(-1.5, 1e10), new Point(NaN, 1),
                new Point(1, NaN), new Point(Infinity, -Infinity), subclassed
            ];
            for each (var value:* in centers) {
                assign(create(attached), "projectionCenter", value);
            }
        }

        private function testCenterReference():void {
            for each (var attached:Boolean in [false, true]) {
                trace("// projectionCenter reference, attached: " + attached);
                var projection:PerspectiveProjection = create(attached);
                trace("same object: " + (projection.projectionCenter == projection.projectionCenter));
                projection.projectionCenter.x = 1000;
                trace("getter's result changed: " + projection.projectionCenter);

                var point:Point = new Point(1, 2);
                projection.projectionCenter = point;
                point.x = 2000;
                trace("setter's argument changed: " + projection.projectionCenter);
            }
        }

        private function create(attached:Boolean):PerspectiveProjection {
            var projection:PerspectiveProjection = new PerspectiveProjection();
            if (attached) {
                sprite = new Sprite();
                sprite.transform.perspectiveProjection = projection;
                projection = sprite.transform.perspectiveProjection;
            } else {
                sprite = null;
            }
            projection.fieldOfView = 60;
            projection.projectionCenter = new Point(10, 20);
            return projection;
        }

        private function assign(projection:PerspectiveProjection, property:String, value:*):void {
            var label:String = property + " = " + describe(value);
            try {
                projection[property] = value;
                trace(label);
            } catch (e:Error) {
                trace(label + " -> " + Object(e).constructor);
                trace(e.getStackTrace());
            }
            traceProjection(projection);
            if (sprite != null) {
                trace("  from the display object:");
                traceProjection(sprite.transform.perspectiveProjection);
            }
        }

        private static function traceProjection(projection:PerspectiveProjection):void {
            trace("  fieldOfView: " + projection.fieldOfView);
            trace("  focalLength: " + projection.focalLength);
            trace("  projectionCenter: " + projection.projectionCenter);
            trace("  toMatrix3D: " + projection.toMatrix3D().rawData);
        }

        private static function describe(value:*):String {
            if (value is Noisy) {
                return "[Noisy]";
            }
            if (value === 0 && 1 / value < 0) {
                return "-0";
            }
            return value is String ? "\"" + value + "\"" : String(value);
        }
    }
}

import flash.geom.Point;

// Traces when it's converted to a number.
class Noisy {
    private var value:Number;

    public function Noisy(value:Number) {
        this.value = value;
    }

    public function valueOf():Object {
        trace("valueOf()");
        return value;
    }
}

// Traces when it's cloned.
class NoisyPoint extends Point {
    public function NoisyPoint(x:Number, y:Number) {
        super(x, y);
    }

    override public function clone():Point {
        trace("clone()");
        return super.clone();
    }
}
