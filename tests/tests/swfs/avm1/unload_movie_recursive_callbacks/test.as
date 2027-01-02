stop();

var host = this;
var records = [];
var frame = 0;

// Use a named callback so Rascal can compile the watch() call.
function watchedChanged(name, oldValue, newValue, userData) {
    userData.watchCalls = userData.watchCalls + 1;
    return newValue;
}

function observe(label, clip, customPrototype, watchProperty) {
    var record = {
        label: label,
        clip: clip,
        unloadCalls: 0,
        watchCalls: 0
    };

    clip.customValue = 123;
    clip.watched = 10;

    if (customPrototype) {
        var prototype = { inheritedValue: 456 };
        prototype.__proto__ = clip.__proto__;
        clip.__proto__ = prototype;
    }

    if (watchProperty) {
        clip.watch("watched", watchedChanged, record);
    }

    clip.onUnload = function() {
        trace(
            label
            + " onUnload entry customValue=" + this.customValue
            + " name=" + this._name
            + " sameAsClip=" + (this == clip)
        );
        record.unloadCalls = record.unloadCalls + 1;
        record.handlerCustomType = typeof(this.customValue);
        record.handlerThis = this;
    };

    records.push(record);
}

function makeTree(name, depth, customPrototype, watchProperty) {
    var parent = host.createEmptyMovieClip(name, depth);
    var child = parent.createEmptyMovieClip("child", 1);

    observe(name + "/parent", parent, customPrototype, watchProperty);
    observe(name + "/child", child, customPrototype, watchProperty);

    return {
        parent: parent,
        child: child
    };
}

var baseline = makeTree("baseline", 1, false, false);
var prototypeOnly = makeTree("prototypeOnly", 2, true, false);
var watcherOnly = makeTree("watcherOnly", 3, false, true);
var both = makeTree("both", 4, true, true);

var removeControl = makeTree("removeControl", 5, true, true);

host.onEnterFrame = function() {
    frame++;

    if (frame == 2) {
        trace("--- baseline ---");
        baseline.parent.unloadMovie();
    }

    if (frame == 5) {
        trace("--- custom prototype only ---");
        prototypeOnly.parent.unloadMovie();
    }

    if (frame == 8) {
        trace("--- watcher only ---");
        watcherOnly.parent.unloadMovie();
    }

    if (frame == 11) {
        trace("--- prototype and watcher ---");
        both.parent.unloadMovie();

        trace("--- removal control ---");
        removeControl.parent.removeMovieClip();
    }

    if (frame == 18) {
        trace("--- final callback counts ---");

        for (var i = 0; i < records.length; i++) {
            var r = records[i];

            trace(r.label
                + " unloadCalls=" + r.unloadCalls
                + " handlerCustom=" + r.handlerCustomType
                + " watchCalls=" + r.watchCalls);
        }

        trace("RECURSIVE_UNLOAD_DIAGNOSTIC_COMPLETE");
        delete host.onEnterFrame;
    }
};
