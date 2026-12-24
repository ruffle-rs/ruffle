stop();

var keyCodes = [65, 37, 32, 16, 17, 66];
var keyNames = ["a", "arrowLeft", "space", "shift", "control", "b"];
var keyStates = [false, false, false, false, false, false];
var reported = false;

onEnterFrame = function() {
    for (var i = 0; i < keyCodes.length; i++) {
        var down = Key.isDown(keyCodes[i]);
        if (down != keyStates[i]) {
            trace(keyNames[i] + "=" + down);
            keyStates[i] = down;
        }
    }
    if (!reported && Key.isDown(66)) {
        reported = true;
        var states = [];
        for (var j = 0; j < keyCodes.length - 1; j++) {
            states.push(keyNames[j] + "=" + Key.isDown(keyCodes[j]));
        }
        trace("checkpoint " + states.join(" "));
    }
};
