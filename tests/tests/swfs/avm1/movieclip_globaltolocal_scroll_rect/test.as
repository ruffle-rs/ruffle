var rows = [];
var depth = 1;

function scrolled(s1, s2, scroll, mirror, off) {
    var grandparent = _root.createEmptyMovieClip("g" + depth, depth);
    depth++;
    var parent = grandparent.createEmptyMovieClip("p", 1);
    var child = parent.createEmptyMovieClip("c", 1);
    grandparent.transform.matrix = new flash.geom.Matrix(s1, 0, 0, s1, off, 7);
    parent.transform.matrix = new flash.geom.Matrix(s2, 0, 0, s2, 1.15, off);
    child.transform.matrix = new flash.geom.Matrix(mirror / (s1 * s2), 0, 0, 1 / (s1 * s2), off, 4);
    child.scrollRect = new flash.geom.Rectangle(scroll, scroll, 100, 100);
    child.beginFill(0xFF0000);
    child.moveTo(0, 0);
    child.lineTo(50, 0);
    child.lineTo(50, 50);
    child.lineTo(0, 50);
    child.lineTo(0, 0);
    child.endFill();
    rows.push({name: "s1 " + s1 + ", s2 " + s2 + ", scroll " + scroll + ", mirror " + mirror + ", off " + off, child: child});
}

function parentScrolled(s1, parentScroll, scroll, mirror) {
    var grandparent = _root.createEmptyMovieClip("g" + depth, depth);
    depth++;
    var parent = grandparent.createEmptyMovieClip("p", 1);
    var child = parent.createEmptyMovieClip("c", 1);
    grandparent.transform.matrix = new flash.geom.Matrix(s1, 0, 0, s1, 3.35, 7);
    parent.transform.matrix = new flash.geom.Matrix(mirror / s1, 0, 0, 1 / s1, 1.15, 3.35);
    child.transform.matrix = new flash.geom.Matrix(1, 0, 0, 1, 3.35, 4.05);
    parent.scrollRect = new flash.geom.Rectangle(parentScroll, parentScroll, 100, 100);
    child.scrollRect = new flash.geom.Rectangle(scroll, scroll, 100, 100);
    child.beginFill(0xFF0000);
    child.moveTo(0, 0);
    child.lineTo(50, 0);
    child.lineTo(50, 50);
    child.lineTo(0, 50);
    child.lineTo(0, 0);
    child.endFill();
    rows.push({name: "s1 " + s1 + ", parent scroll " + parentScroll + ", scroll " + scroll + ", mirror " + mirror, child: child});
}

scrolled(40, 1, 1, 1, 5);
scrolled(40, 1, 3, 1, 5);
scrolled(40, 1, -3, 1, 5);
scrolled(40, 1, 0.9, 1, 5);
scrolled(40, 1, 1.1, 1, 5);
scrolled(100, 1, 3, 1, 3.35);
scrolled(10000, 1, 7, 1, 5);
scrolled(0.5, 1, 3, 1, 5);
scrolled(0.3, 1, 1, 1, 5);
scrolled(0.1, 1, 7, 1, 3.35);
scrolled(1.3, 1, 3, 1, 5);
scrolled(3, 1, 1, 1, 5);
scrolled(7, 1, -3, 1, 3.35);
scrolled(40, 4, 1, 1, 5);
scrolled(2, 0.2, 3, 1, 5);
scrolled(0.3, 4, 7, 1, 3.35);
scrolled(40, 1, 1, -1, 5);
scrolled(1.3, 4, -3, -1, 3.35);
scrolled(0.1, 0.2, 3, -1, 5);
parentScrolled(40, 1, 3, 1);
parentScrolled(40, -3, -7, 1);
parentScrolled(100, 7, 1, 1);
parentScrolled(1.3, -3, 3, 1);
parentScrolled(40, 3, 1, -1);
parentScrolled(40, -3, 3, -1);
parentScrolled(7, -3, 1, -1);

// Read the positions after a frame has been rendered.
_root.onEnterFrame = function() {
    delete _root.onEnterFrame;
    for (var i = 0; i < rows.length; i++) {
        var child = rows[i].child;
        var global = {x: 0, y: 0};
        child.localToGlobal(global);
        var local = {x: 100.5, y: 50.25};
        child.globalToLocal(local);
        var bounds = child.getBounds(_root);
        trace(rows[i].name + ": localToGlobal " + global.x + " " + global.y +
            ", globalToLocal " + local.x + " " + local.y +
            ", getBounds " + bounds.xMin + " " + bounds.yMin + " " + bounds.xMax + " " + bounds.yMax);
    }
};
