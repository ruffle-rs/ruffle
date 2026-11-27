Stage.scaleMode = "noScale";
Stage.align = "TL";

// Movie clips created by ActionScript, at the same depth in two parents.
var childDepth = 1;
var scripted1 = _root.createEmptyMovieClip("scripted1", _root.getNextHighestDepth());
var scripted2 = _root.createEmptyMovieClip("scripted2", _root.getNextHighestDepth());
scripted1._y = 200;
scripted2._x = 200;
scripted2._y = 200;
var parents = [scripted1, scripted2];
for (var i = 0; i < parents.length; i++) {
    var box = parents[i].createEmptyMovieClip("b", childDepth);
    box.beginFill(0x3333CC);
    box.moveTo(0, 0);
    box.lineTo(100, 0);
    box.lineTo(100, 40);
    box.lineTo(0, 40);
    box.lineTo(0, 0);
    box.endFill();
}

function makeHandler(eventName) {
    return function () {
        trace(this._parent._name + "." + this._name + ": " + eventName);
    };
}

var eventNames = ["onPress", "onRelease", "onReleaseOutside", "onRollOver", "onRollOut"];
var objects = [buttons1.b, buttons2.b, clips1.b, clips2.b, scripted1.b, scripted2.b];
for (var i = 0; i < objects.length; i++) {
    var obj = objects[i];
    for (var j = 0; j < eventNames.length; j++) {
        var eventName = eventNames[j];
        obj[eventName] = makeHandler(eventName);
    }
}

done.onRelease = function () {
    trace("Done");
};

stop();
