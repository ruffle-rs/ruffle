// Tests MovieClip.localToGlobal and MovieClip.globalToLocal with points whose
// coordinates aren't plain numbers, are special numbers, or are special
// properties (e.g. virtual, inherited, read-only), and with clips that have
// unusual transforms.
//
// Unless noted otherwise, methods are called on a clip which is moved and
// scaled differently on both axes, so that every conversion changes the point.

var parent = _root.createEmptyMovieClip("parent", 1);
parent._x = 100;
parent._y = 50;
var clip = parent.createEmptyMovieClip("clip", 1);
clip._x = 7;
clip._y = -3;
clip._xscale = 200;
clip._yscale = 50;

var methods = ["localToGlobal", "globalToLocal"];

function describe(value) {
    if (typeof value == "string") {
        return "\"" + value + "\"";
    }
    if (typeof value == "object") {
        // Converting objects to strings would call their methods.
        return "object";
    }
    return typeof value + " " + value;
}

function tracePoint(label, point) {
    trace(label + ": x = " + describe(point.x) + ", y = " + describe(point.y));
}

// Calls both methods with points returned by `create`. Tracing a point may call
// its getters too, so the end of each call is marked by tracing its result.
// `reveal` makes properties of the point readable again if they were hidden.
function test(label, create, reveal) {
    trace("// " + label);
    for (var i = 0; i < methods.length; i++) {
        var point = create();
        var result = clip[methods[i]](point);
        trace(methods[i] + " -> " + describe(result));
        if (reveal) {
            reveal(point);
        }
        tracePoint("point", point);
    }
}

function testValues() {
    var values = [
        0, 1.23, 0.024, 0.025, 0.026, 0.05, -0.024, -0.026, -1.5, 1e6, 53687091, 107374182.35,
        107374182.4, 214748364.8, -107374182.4, -1e10, 1e300, 0 / 0, 1 / 0, -1 / 0
    ];
    for (var i = 0; i < methods.length; i++) {
        trace("// " + methods[i] + ", numbers");
        for (var j = 0; j < values.length; j++) {
            // The other coordinate shows whether they affect each other.
            var first = {x: values[j], y: 1};
            clip[methods[i]](first);
            var second = {x: 1, y: values[j]};
            clip[methods[i]](second);
            tracePoint(describe(values[j]) + " as x", first);
            tracePoint(describe(values[j]) + " as y", second);
        }
    }

    var others = [undefined, null, true, "5", "text", "", new Number(5), {}, noisy("coordinate", 5)];
    var names = [
        "undefined", "null", "true", "\"5\"", "\"text\"", "\"\"",
        "Number object", "object", "object with valueOf"
    ];
    for (var i = 0; i < methods.length; i++) {
        trace("// " + methods[i] + ", other types");
        for (var j = 0; j < others.length; j++) {
            var first = {x: others[j], y: 1};
            clip[methods[i]](first);
            var second = {x: 1, y: others[j]};
            clip[methods[i]](second);
            tracePoint(names[j] + " as x", first);
            tracePoint(names[j] + " as y", second);
        }
    }
}

function noisy(name, value) {
    return {
        valueOf: function() {
            trace("valueOf " + name);
            return value;
        },
        toString: function() {
            trace("toString " + name);
            return name;
        }
    };
}

function testArguments() {
    trace("// arguments");
    for (var i = 0; i < methods.length; i++) {
        var method = methods[i];
        trace(method + "() -> " + describe(clip[method]()));
        trace(method + "(undefined) -> " + describe(clip[method](undefined)));
        trace(method + "(null) -> " + describe(clip[method](null)));
        trace(method + "(5) -> " + describe(clip[method](5)));
        trace(method + "(\"text\") -> " + describe(clip[method]("text")));

        var first = {x: 1, y: 1};
        var second = {x: 1, y: 1};
        trace(method + "(point, point) -> " + describe(clip[method](first, second)));
        tracePoint("first", first);
        tracePoint("second", second);
    }
}

function testKindsOfObjects() {
    test("missing x", function() { return {y: 1}; });
    test("missing y", function() { return {x: 1}; });
    test("no properties", function() { return {}; });
    if (_root.getSWFVersion() >= 8) {
        test("flash.geom.Point", function() { return new flash.geom.Point(1, 1); });
    }
    test("array", function() { var a = [1, 2]; a.x = 1; a.y = 1; return a; });
    test("function", function() { var f = function() {}; f.x = 1; f.y = 1; return f; });
    test("Number object", function() { var n = new Number(5); n.x = 1; n.y = 1; return n; });
    test("movie clip", function() {
        var point = _root.createEmptyMovieClip("point", 2);
        point.x = 1;
        point.y = 1;
        return point;
    });
    test("the clip itself", function() { clip.x = 1; clip.y = 1; return clip; });
}

function testSpecialProperties() {
    function virtual(point, name) {
        point["_" + name] = 1;
        point.addProperty(
            name,
            function() { trace("get " + name); return this["_" + name]; },
            function(value) { trace("set " + name + " " + value); this["_" + name] = value; }
        );
    }
    function watched(point) {
        var callback = function(name, before, after) {
            trace("watch " + name + ": " + before + " -> " + after);
            return after + 0.5;
        };
        point.watch("x", callback);
        point.watch("y", callback);
    }

    test("both are virtual", function() {
        var point = {};
        virtual(point, "x");
        virtual(point, "y");
        return point;
    });
    test("x is virtual", function() { var point = {y: 1}; virtual(point, "x"); return point; });
    test("y is virtual", function() { var point = {x: 1}; virtual(point, "y"); return point; });
    test("both are inherited", function() { return {__proto__: {x: 1, y: 1}}; });
    test("x is inherited", function() { return {y: 1, __proto__: {x: 1}}; });
    test("y is inherited", function() { return {x: 1, __proto__: {y: 1}}; });
    test("inherited virtual x", function() {
        var parent = {};
        virtual(parent, "x");
        return {_x: 1, y: 1, __proto__: parent};
    });
    test("__resolve", function() {
        return {__resolve: function(name) { trace("resolve " + name); return 1; }};
    });
    test("watched", function() { var point = {x: 1, y: 1}; watched(point); return point; });
    test("x is read-only", function() {
        var point = {x: 1, y: 1};
        ASSetPropFlags(point, "x", 4, 0);
        return point;
    });
    test("both are hidden", function() {
        var point = {x: 1, y: 1};
        ASSetPropFlags(point, "x,y", 1, 0);
        return point;
    });
    test("both require a newer SWF version", function() {
        var point = {x: 1, y: 1};
        ASSetPropFlags(point, "x,y", 0x2000, 0);
        return point;
    }, function(point) {
        ASSetPropFlags(point, "x,y", 0, 0x2000);
    });
}

function convert(target) {
    for (var i = 0; i < methods.length; i++) {
        var point = {x: 10, y: 20};
        target[methods[i]](point);
        tracePoint(methods[i], point);
    }
}

function testTransforms() {
    trace("// root");
    convert(_root);
    trace("// moved root");
    _root._x = 30;
    _root._xscale = 50;
    convert(_root);
    convert(clip);
    _root._x = 0;
    _root._xscale = 100;

    trace("// rotation");
    clip._rotation = 30;
    convert(clip);
    clip._rotation = 0;

    trace("// scaleX = 0");
    clip._xscale = 0;
    convert(clip);
    trace("// scaleX = 0, scaleY = 0");
    clip._yscale = 0;
    convert(clip);
    trace("// scaleX = 200, scaleY = 0");
    clip._xscale = 200;
    convert(clip);
    trace("// very small scale");
    clip._yscale = 0.001;
    convert(clip);
    trace("// negative scale");
    clip._yscale = -100;
    convert(clip);
    clip._yscale = 50;

    trace("// parent with scaleX = 0");
    parent._xscale = 0;
    convert(clip);
    parent._xscale = 100;

    trace("// invisible");
    clip._visible = false;
    convert(clip);
    clip._visible = true;
}

function testThis() {
    trace("// other values of this");
    parent.createTextField("field", 2, 10, 10, 50, 50);
    var targets = [{}, {_x: 5, _y: 5}, parent.field];
    var names = ["object", "object with position", "text field"];
    for (var i = 0; i < methods.length; i++) {
        for (var j = 0; j < targets.length; j++) {
            var point = {x: 1, y: 1};
            targets[j].convert = MovieClip.prototype[methods[i]];
            var result = targets[j].convert(point);
            tracePoint(methods[i] + " on " + names[j] + " -> " + describe(result), point);
        }
    }
}

// The clip is rendered with the new scrollRect only after the script ends, so
// points are converted both immediately and a few frames later.
function testScrollRect() {
    if (_root.getSWFVersion() < 8) {
        trace("// Done");
        return;
    }

    trace("// scrollRect, immediately");
    clip.scrollRect = new flash.geom.Rectangle(5, 6, 50, 60);
    convert(clip);

    var frames = 0;
    _root.onEnterFrame = function() {
        frames++;
        if (frames == 3) {
            trace("// scrollRect, after rendering");
            convert(clip);
            delete _root.onEnterFrame;
            trace("// Done");
        }
    };
}

testValues();
testArguments();
testKindsOfObjects();
testSpecialProperties();
testTransforms();
testThis();
testScrollRect();
