// Tests indices passed to Selection.setSelection, TextField.replaceText and the
// selection used by TextField.replaceSel: out of bounds, reversed or of another
// type. Also tests what changing the text does to the selection, and what
// targets Selection.setFocus accepts.
//
// Every case focuses a text field with 6 characters, where characters 2 and 3
// are selected. The result shows the text, the selection and the caret.
var depth = 0;

function run(name, callback) {
    var field = _root.createTextField("field", ++depth, 0, 0, 100, 20);
    field = _root.field;
    field.type = "input";
    field.text = "abcdef";
    Selection.setFocus(field);
    Selection.setSelection(2, 4);
    var result = callback(field);
    trace(name + ": " + typeof result + ", " + state(field));
    Selection.setFocus(null);
    field.removeTextField();
}

function state(field) {
    return field.text + ", " + selected();
}

function selected() {
    return Selection.getBeginIndex() + "-" + Selection.getEndIndex() + ", caret " + Selection.getCaretIndex();
}

function quote(values) {
    var result = [];
    for (var i = 0; i < values.length; i++) {
        if (values[i] === undefined) {
            result.push("undefined");
        } else {
            result.push(typeof values[i] == "string" ? "\"" + values[i] + "\"" : String(values[i]));
        }
    }
    return "(" + result.join(", ") + ")";
}

var ranges = [
    [], [0], [3], [6], [7], [-1], [0, 0], [0, 6], [0, 100], [6, 6], [7, 8], [100, 200], [4, 2], [6, 0], [-1, 3], [3, -1], [-2, -1],
    [1.9, 3.9], ["1", "3"], ["", "x"], [undefined, 3], [3, undefined], [undefined], [null, 3], [3, null], [NaN, NaN], [Infinity, 1],
    [1, Infinity], [true, false], [{}, {}], [2147483647, 2147483648], [-2147483648, 4294967297], [1, 3, 5]
];

trace("// setSelection");
for (var i = 0; i < ranges.length; i++) {
    run(quote(ranges[i]), function(field) {
        var range = ranges[i];
        switch (range.length) {
            case 0:
                return Selection.setSelection();
            case 1:
                return Selection.setSelection(range[0]);
            case 2:
                return Selection.setSelection(range[0], range[1]);
            default:
                return Selection.setSelection(range[0], range[1], range[2]);
        }
    });
}
run("noisy", function(field) {
    return Selection.setSelection({
        valueOf: function() { trace("first argument"); return 1; }
    }, {
        valueOf: function() { trace("second argument"); return 3; }
    });
});

trace("// replaceSel");
var values = ["X", "", "XYZ", undefined, null, 5];
for (var i = 0; i < values.length; i++) {
    run(quote([values[i]]), function(field) { return field.replaceSel(values[i]); });
}
run("()", function(field) { return field.replaceSel(); });
run("empty selection", function(field) {
    Selection.setSelection(3, 3);
    return field.replaceSel("XYZ");
});
run("empty selection and text", function(field) {
    Selection.setSelection(3, 3);
    return field.replaceSel("");
});
run("everything selected, empty text", function(field) {
    Selection.setSelection(0, 6);
    return field.replaceSel("");
});
run("reversed selection", function(field) {
    Selection.setSelection(4, 2);
    return field.replaceSel("XYZ");
});
run("without focus", function(field) {
    Selection.setFocus(null);
    var result = field.replaceSel("XYZ");
    trace("unfocused: " + state(field));
    Selection.setFocus(field);
    return result;
});

// Not available in all SWF versions
if (typeof TextField.prototype.replaceText == "function") {
    trace("// replaceText");
    for (var i = 0; i < ranges.length; i++) {
        run(quote([ranges[i][0], ranges[i][1]]), function(field) {
            return field.replaceText(ranges[i][0], ranges[i][1], "XY");
        });
    }
    run("two arguments", function(field) { return field.replaceText(0, 1); });
    run("undefined text", function(field) { return field.replaceText(0, 1, undefined); });
    run("empty text", function(field) { return field.replaceText(0, 1, ""); });
}

trace("// changes of the text");
run("shorter text", function(field) { field.text = "abc"; });
run("empty text", function(field) { field.text = ""; });
run("longer text", function(field) { field.text = "abcdefgh"; });

trace("// without a focused text field");
Selection.setFocus(null);
Selection.setSelection(1, 2);
trace("nothing: " + Selection.getFocus() + ", " + selected());
_root.createEmptyMovieClip("clip", 100);
_root.clip.focusEnabled = true;
Selection.setFocus(_root.clip);
Selection.setSelection(1, 2);
trace("clip: " + Selection.getFocus() + ", " + selected());

_root.createTextField("other", 101, 0, 0, 100, 20);
_root.createTextField("field", 1, 0, 0, 100, 20);
_root.clip.createTextField("inner", 1, 0, 0, 100, 20);
_root.createEmptyMovieClip("disabled", 102);
var targets = [
    "field", "_root.field", "/field", "_level0.field", "clip.inner", "clip/inner", "clip", "disabled", "missing", "", undefined, null,
    _root, _root.field, _root.clip.inner, _root.clip, _root.disabled, {}, 5, true
];

// Another text field is focused before every call
function testSetFocus() {
    trace("// setFocus");
    for (var i = 0; i < targets.length; i++) {
        Selection.setFocus(_root.other);
        var result = Selection.setFocus(targets[i]);
        trace(quote([targets[i]]) + " " + typeof targets[i] + ": " + result + ", " + Selection.getFocus());
    }
    Selection.setFocus(_root.other);
    var result = Selection.setFocus();
    trace("(): " + result + ", " + Selection.getFocus());
    Selection.setFocus(null);
}

// Runs a few frames later, when the window of the player is already active
var frames = 0;
_root.onEnterFrame = function() {
    frames++;
    if (frames == 10) {
        delete _root.onEnterFrame;
        testSetFocus();
    }
};
