Stage.scaleMode = "noScale";
Stage.align = "TL";

var eventNames = ["onPress", "onRelease", "onReleaseOutside", "onRollOver", "onRollOut"];

function makeHandler(eventName, label, gotoFrame) {
    return function () {
        trace(this._parent._name + "." + this._name + " (" + label + "): " + eventName);

        if (eventName == "onPress" && gotoFrame != 0) {
            _root.gotoAndStop(gotoFrame);
        }
    };
}

function setUp(button, label, gotoFrame) {
    for (var i = 0; i < eventNames.length; i++) {
        var eventName = eventNames[i];
        button[eventName] = makeHandler(eventName, label, gotoFrame);
    }
}

setUp(b, "original", 2);
setUp(p.b, "original", 3);

done.onRelease = function () {
    trace("Done");
};

stop();
