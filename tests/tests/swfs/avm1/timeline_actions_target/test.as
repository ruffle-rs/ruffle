// Tests actions that control the timeline of the current target (e.g.
// nextFrame, play, gotoAndStop) with targets of various kinds set by
// tellTarget: movie clips, a button, a text field, targets that don't exist
// and a clip that is removed after it becomes the target.
//
// There are three timelines with five frames: the root, "runner" (the clip
// this code belongs to) and "runner.child". Every case runs twice, with all of
// them stopped at frame 3 and with all of them playing from frame 3. Their
// current frames are traced right after the action and once again on the next
// frame, which shows whether they're playing.
//
// This is the script of the first frame of "runner", and may be executed more
// than once, but only the first execution starts the test.
if (!_global.started) {
    _global.started = true;

    var actions = [
        "nextFrame", "prevFrame", "play", "stop", "gotoAndStop(5)",
        "gotoAndPlay(2)", "gotoAndStop(\"label\")", "gotoAndStop(\"missing\")",
        "gotoAndStop(frame)", "gotoAndPlay(frame)", "gotoAndStop(path)"
    ];
    // Paths are relative to "runner".
    var targets = [
        "child", "", "/", "..", "button", "field", "missing",
        "child/missing", "removed"
    ];

    var run = function(action, target) {
        var frame = 2;
        var path = "/runner/child:5";
        if (target == "removed") {
            _root.runner.child.duplicateMovieClip("removed", 50);
        }
        tellTarget (target) {
            if (target == "removed") {
                _root.runner.removed.removeMovieClip();
            }
            switch (action) {
                case "nextFrame": nextFrame(); break;
                case "prevFrame": prevFrame(); break;
                case "play": play(); break;
                case "stop": stop(); break;
                case "gotoAndStop(5)": gotoAndStop(5); break;
                case "gotoAndPlay(2)": gotoAndPlay(2); break;
                case "gotoAndStop(\"label\")": gotoAndStop("label"); break;
                case "gotoAndStop(\"missing\")": gotoAndStop("missing"); break;
                case "gotoAndStop(frame)": gotoAndStop(frame); break;
                case "gotoAndPlay(frame)": gotoAndPlay(frame); break;
                case "gotoAndStop(path)": gotoAndStop(path); break;
            }
        }
    };

    var frames = function() {
        return _root._currentframe + " " + _root.runner._currentframe + " " + _root.runner.child._currentframe;
    };

    var reset = function(playing) {
        _root.gotoAndStop(3);
        _root.runner.gotoAndStop(3);
        _root.runner.child.gotoAndStop(3);
        if (playing) {
            _root.play();
            _root.runner.play();
            _root.runner.child.play();
        }
    };

    var index = 0;
    var controller = _root.createEmptyMovieClip("controller", 100);
    controller.onEnterFrame = function() {
        if (index > 0) {
            trace("  next frame: " + frames());
        }
        if (index == 2 * actions.length * targets.length) {
            delete this.onEnterFrame;
            reset(false);
            trace("// Done");
            return;
        }

        var playing = index >= actions.length * targets.length;
        var action = actions[int(index / targets.length) % actions.length];
        var target = targets[index % targets.length];
        index++;

        reset(playing);
        trace("// " + action + ", target \"" + target + "\", " + (playing ? "playing" : "stopped"));
        run(action, target);
        trace("  immediately: " + frames());
    };
}
