trace("placedByClipEvent onClipEvent(keyDown) " + Key.getCode());

if (Key.getCode() == Key.LEFT && _currentframe == 1) {
    gotoAndStop(2);
}
