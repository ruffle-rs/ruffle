// Tests MovieClip.swapDepths with different targets and depths.
//
// Every case creates the same clips: "a", "b" and "c" next to each other,
// "a.child", "b.child" and a text field, and removes another clip. After the
// call, the depths of the siblings are traced, together with which of them is
// found at each of the traced depths.
var names = ["a", "b", "c", "field"];

function prepare() {
    var container = _root.createEmptyMovieClip("container", 1);
    container.createEmptyMovieClip("a", 3);
    container.createEmptyMovieClip("b", 10);
    container.createEmptyMovieClip("c", 20);
    container.createTextField("field", 30, 0, 0, 10, 10);
    container.a.createEmptyMovieClip("child", 5);
    container.b.createEmptyMovieClip("child", 6);
    container.createEmptyMovieClip("removed", 40);
    removed = container.removed;
    container.removed.removeMovieClip();
    before = state(container);
    return container;
}

function report(name, result) {
    var after = state(_root.container);
    trace(name + ": " + result + (before == after ? ", no change" : ", " + after));
}

function run(name, path, callback) {
    var container = prepare();
    report(name, callback(eval("container" + path), container));
}

function state(container) {
    var result = "";
    for (var i = 0; i < names.length; i++) {
        var clip = container[names[i]];
        var depth = clip.getDepth();
        result += names[i] + "=" + depth;
        if (container.getInstanceAtDepth(depth) != clip) {
            result += "(found " + container.getInstanceAtDepth(depth) + ")";
        }
        result += " ";
    }
    return result + "next=" + container.getNextHighestDepth() + " children=" + container.a.child.getDepth() + "," + container.b.child.getDepth();
}

trace("// siblings");
run("clip", ".a", function(clip, container) { return clip.swapDepths(container.b); });
run("lower clip", ".b", function(clip, container) { return clip.swapDepths(container.a); });
run("text field", ".a", function(clip, container) { return clip.swapDepths(container.field); });
run("itself", ".a", function(clip, container) { return clip.swapDepths(clip); });

trace("// other clips");
run("child", ".a", function(clip, container) { return clip.swapDepths(clip.child); });
run("child of a sibling", ".a", function(clip, container) { return clip.swapDepths(container.b.child); });
run("parent", ".a", function(clip, container) { return clip.swapDepths(container); });
run("root", ".a", function(clip, container) { return clip.swapDepths(_root); });
run("removed", ".a", function(clip, container) { return clip.swapDepths(removed); });
run("parent called on a child", ".a.child", function(clip, container) { return clip.swapDepths(container.a); });

// Every path is used in calls made in different ways: as a method and using
// Function.call and Function.apply. The code runs in _root, or in "container"
// selected with tellTarget. The same paths are also used by code on the timeline
// of another clip, see caller.as.
trace("// paths");
var paths = [
    "b", "missing", "field", "child", "../b", "_parent.b", "_parent/b", "../field", "container.b", "container/b", "container:b",
    "../container/b", "caller.container.b", "_root.container.b", "_level0.container.b", "/container/b", "/container/b/child", "..",
    "_root", "/", "this", "", "undefined"
];
for (var i = 0; i < paths.length; i++) {
    var path = paths[i];
    var name = "\"" + path + "\"";
    run(name + " method", ".a", function(clip, container) { return clip.swapDepths(path); });
    run(name + " call", ".a", function(clip, container) { return clip.swapDepths.call(clip, path); });
    run(name + " apply", ".a", function(clip, container) { return clip.swapDepths.apply(clip, [path]); });
    run(name + " method, tellTarget", ".a", function(clip, container) {
        var result;
        var target = path;
        tellTarget (container) {
            result = clip.swapDepths(target);
        }
        return result;
    });
    run(name + " call, tellTarget", ".a", function(clip, container) {
        var result;
        var target = path;
        tellTarget (container) {
            result = clip.swapDepths.call(clip, target);
        }
        return result;
    });
}

trace("// depths");
var depths = [
    0, 3, 10, 20, 30, 15, 5, -1, -16384, -16385, -16383, 1048575, 1048576, 2130690044, 2130690045, 2130690046,
    2147483647, 2147483648, 4294967296, 4294967306, -4294967296, 10.5, 10.99, -0.5, -1.5, 0 / 0, 1 / 0, -1 / 0
];
for (var i = 0; i < depths.length; i++) {
    run(depths[i], ".a", function(clip, container) { return clip.swapDepths(depths[i]); });
}

trace("// other types");
run("no arguments", ".a", function(clip, container) { return clip.swapDepths(); });
run("undefined", ".a", function(clip, container) { return clip.swapDepths(undefined); });
run("null", ".a", function(clip, container) { return clip.swapDepths(null); });
run("true", ".a", function(clip, container) { return clip.swapDepths(true); });
run("\"10\"", ".a", function(clip, container) { return clip.swapDepths("10"); });
run("{}", ".a", function(clip, container) { return clip.swapDepths({}); });
run("[10]", ".a", function(clip, container) { return clip.swapDepths([10]); });
run("new Number(10)", ".a", function(clip, container) { return clip.swapDepths(new Number(10)); });
run("two arguments", ".a", function(clip, container) { return clip.swapDepths(10, 20); });
run("noisy object", ".a", function(clip, container) {
    return clip.swapDepths({
        valueOf: function() { trace("valueOf called"); return 10; },
        toString: function() { trace("toString called"); return "../b"; }
    });
});

trace("// swap back and forth");
var clips = _root.createEmptyMovieClip("clips", 2);
var first = clips.createEmptyMovieClip("first", 1);
var second = clips.createEmptyMovieClip("second", 2);
first.swapDepths(second);
trace("with the clip: " + first.getDepth() + " " + second.getDepth());
first.swapDepths(1);
trace("with its depth: " + first.getDepth() + " " + second.getDepth());
first.swapDepths(3);
trace("to a free depth: " + first.getDepth() + " " + second.getDepth() + " " + clips.getInstanceAtDepth(1));
second.swapDepths(1);
trace("to a vacated depth: " + first.getDepth() + " " + second.getDepth() + " " + clips.getInstanceAtDepth(2));
var order = [];
for (var name in clips) {
    order.push(name);
}
trace("enumeration: " + order);
second.swapDepths(-5);
second.removeMovieClip();
trace("removed at a negative depth: " + clips.second);
second.swapDepths(5);
second.removeMovieClip();
trace("removed at a positive depth: " + clips.second);
