function describe(label) {
    trace(label + ": typeof btn " + typeof(_root.btn) + ", btn._width " + _root.btn._width + ", btn._height " + _root.btn._height);
}

describe("before loadMovie");
loadMovie("child.swf", "_root.btn");
describe("after loadMovie");

var frames = 0;
_root.onEnterFrame = function() {
    frames = frames + 1;
    if (frames == 10) {
        describe("10 frames later");
        delete _root.onEnterFrame;
        trace("Done");
    }
};
