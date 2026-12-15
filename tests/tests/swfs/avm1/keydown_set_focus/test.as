// Tests which object Enter presses and arrow keys and Tab move the focus
// from when a `Key` listener calls `Selection.setFocus()` for that key
// press.
//
// Three clips with `onPress` and `onRelease` are stacked vertically. Keys
// are pressed in this order:
// - Tab, without a `setFocus()` call.
// - Enter, with the listener focusing `second`.
// - Down, with the listener focusing `first`.
// - Tab, with the listener focusing `third`.

function makeClip(name, depth, y) {
    var clip = _root.createEmptyMovieClip(name, depth);
    clip.beginFill(0x0000FF);
    clip.moveTo(0, 0);
    clip.lineTo(100, 0);
    clip.lineTo(100, 30);
    clip.lineTo(0, 30);
    clip.lineTo(0, 0);
    clip.endFill();
    clip._x = 10;
    clip._y = y;

    clip.onPress = function() {
        trace(this + " onPress");
    };
    clip.onRelease = function() {
        trace(this + " onRelease");
    };

    return clip;
}

function focusFor(keyCode) {
    if (keyCode == Key.ENTER) {
        return second;
    }

    if (keyCode == Key.DOWN) {
        return first;
    }

    if (keyCode == Key.TAB && keyUps > 0) {
        return third;
    }

    return null;
}

var first = makeClip("first", 1, 10);
var second = makeClip("second", 2, 60);
var third = makeClip("third", 3, 110);

var keyUps = 0;
var listener = {};

listener.onKeyDown = function() {
    trace("Key.onKeyDown " + Key.getCode() + ", focus: " + Selection.getFocus());

    var target = focusFor(Key.getCode());

    if (target != null) {
        Selection.setFocus(target);
        trace("setFocus: " + Selection.getFocus());
    }
};

listener.onKeyUp = function() {
    trace("Key.onKeyUp " + Key.getCode() + ", focus: " + Selection.getFocus());
    keyUps++;

    if (keyUps == 4) {
        Key.removeListener(listener);
        trace("// Done");
    }
};

Key.addListener(listener);
