stop();

var keyCodes = [65, 37, 32, 16, 17, 66];
var keyNames = ["a", "arrowLeft", "space", "shift", "control", "b"];
var keyStates = [false, false, false, false, false, false];

onEnterFrame = function() {
    for (var i = 0; i < keyCodes.length; i++) {
        var down = Key.isDown(keyCodes[i]);
        if (down != keyStates[i]) {
            trace(keyNames[i] + "=" + down);
            keyStates[i] = down;
        }
    }
};
