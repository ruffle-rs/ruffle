// Tests whether buttons that keyDown handlers place or remove during a key
// press receive the keyPress event of that key press.
//
// Each clip has a keyPress button and a `trace` frame script on its second
// frame:
// - `placedByListener` ("<Right>") is moved to frame 2 by a `Key` listener
//   when Right is first pressed.
// - `placedByClipEvent` ("<Left>") moves to frame 2 in its
//   `onClipEvent(keyDown)` when Left is first pressed.
// - `removedByListener` ("<Up>") starts on frame 2 and is moved to frame 1
//   by a `Key` listener when Up is pressed for the second time.
// - `removedByClipEvent` ("<Down>") starts on frame 2 and removes itself in
//   its `onClipEvent(keyDown)` when Down is pressed for the second time.
// Right, Left, Up and Down are pressed in this order, twice.

removedByListener.gotoAndStop(2);
removedByClipEvent.gotoAndStop(2);

// `removeMovieClip()` only removes clips at a non-negative depth.
removedByClipEvent.swapDepths(100);

var keyUps = 0;
var listener = {};

listener.onKeyDown = function() {
    if (Key.getCode() == Key.RIGHT && placedByListener._currentframe == 1) {
        placedByListener.gotoAndStop(2);
    }

    if (Key.getCode() == Key.UP && keyUps >= 4) {
        removedByListener.gotoAndStop(1);
    }
};

listener.onKeyUp = function() {
    trace("Key.onKeyUp " + Key.getCode());
    keyUps++;

    if (keyUps == 8) {
        Key.removeListener(listener);
        trace("// Done");
    }
};

Key.addListener(listener);
