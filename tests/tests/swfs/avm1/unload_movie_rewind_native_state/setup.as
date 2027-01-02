trace("UNLOAD_EVENT_GUARD_SAME_INSTANCE_START");

if (_global.unloadGuardSameInstancePhase == undefined) {
    _global.unloadGuardSameInstancePhase = 0;
    _global.unloadGuardSameInstanceTicks = 0;
    _global.unloadGuardSameInstanceOriginal = target;

    // An unloaded MovieClip keeps its native display state across a parent
    // timeline rewind. Check both its position and alpha: the frame-1
    // PlaceObject tag does not specify either property.
    target._x = 137;
    target._y = 91;
    target._alpha = 40;
    _global.unloadGuardSameInstanceExpectedAlpha = target._alpha;

    trace("original target depth=" + target.getDepth());
    trace("original target display properties="
        + target._x + "," + target._y + "," + target._alpha);

    this.onEnterFrame = function() {
        _global.unloadGuardSameInstanceTicks++;

        if (_global.unloadGuardSameInstancePhase == 0
            && this._currentframe == 2) {
            _global.unloadGuardSameInstancePhase = 1;
            trace("first unloadMovie");
            target.unloadMovie();
        } else if (_global.unloadGuardSameInstancePhase == 1
            && target._totalframes == 0) {
            _global.unloadGuardSameInstancePhase = 2;
            var alphaImmediatelyAfterUnload =
                target._alpha == _global.unloadGuardSameInstanceExpectedAlpha;
            trace("display properties immediately after unload="
                + target._x + "," + target._y + "," + target._alpha);
            trace("unload completed; rewind parent timeline");

            this.gotoAndStop(1);

            var restored = this["target"];
            var samePathReference =
                restored == _global.unloadGuardSameInstanceOriginal;
            var emptyTimelinePreserved = restored._totalframes == 0;
            var xPreserved = restored._x == 137;
            var yPreserved = restored._y == 91;
            var alphaPreserved =
                restored._alpha == _global.unloadGuardSameInstanceExpectedAlpha;

            trace("target totalframes after rewind=" + restored._totalframes);
            trace("retained MovieClip reference equality=" + samePathReference);
            trace("display properties after rewind="
                + restored._x + "," + restored._y + "," + restored._alpha);

            // AVM1 MovieClip references compare by path, so equality alone
            // cannot distinguish the retained display object from a new
            // timeline instance. Compare native properties to the values
            // actually read back before unloading (alpha is quantized).
            if (samePathReference
                && emptyTimelinePreserved
                && xPreserved
                && yPreserved
                && alphaImmediatelyAfterUnload
                && alphaPreserved) {
                trace("UNLOAD_EVENT_GUARD_SAME_INSTANCE_COMPLETE");
            } else {
                trace("UNLOAD_EVENT_GUARD_SAME_INSTANCE_FAILED");
            }

            delete this.onEnterFrame;
        } else if (_global.unloadGuardSameInstanceTicks >= 18
            && _global.unloadGuardSameInstancePhase != 2) {
            trace("UNLOAD_EVENT_GUARD_SAME_INSTANCE_TIMEOUT"
                + " phase=" + _global.unloadGuardSameInstancePhase
                + " frame=" + this._currentframe
                + " target totalframes=" + target._totalframes);
            delete this.onEnterFrame;
        }
    };
}
