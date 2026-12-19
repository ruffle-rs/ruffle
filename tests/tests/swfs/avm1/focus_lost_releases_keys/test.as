stop();

var frames = 0;
onEnterFrame = function() {
    frames++;
    trace("frame " + frames + " a=" + Key.isDown(65) + " b=" + Key.isDown(66));
};
