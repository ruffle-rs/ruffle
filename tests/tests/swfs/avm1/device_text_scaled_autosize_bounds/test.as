function printBounds(label, parent, api) {
    var bounds;
    if (api == "getRect") {
        bounds = parent.getRect(parent);
    } else {
        bounds = parent.getBounds(parent);
    }
    trace(label + " xMin=" + bounds.xMin + " xMax=" + bounds.xMax
        + " width=" + (bounds.xMax - bounds.xMin));
}

function check(api, scale, depth, readBeforeScale) {
    var parent = _root.createEmptyMovieClip("parent" + depth, depth);
    parent.createTextField("sample", 1, 0, 0, 450, 40);

    var field = parent.sample;
    var format = new TextFormat();
    format.font = "TestFont";
    format.size = 17;
    field.embedFonts = false;
    field.autoSize = "left";
    field.setNewTextFormat(format);
    field.text = "abababababababab";

    trace("CASE " + api + " scale=" + scale + " readBeforeScale=" + readBeforeScale);
    if (readBeforeScale) {
        printBounds("beforeScale", parent, api);
    }

    parent._xscale = scale;
    parent._yscale = scale;
    printBounds("first", parent, api);
    trace("textWidth " + field.textWidth);
    printBounds("afterTextWidth", parent, api);
}

trace("AVM1_AUTOSIZE_READ_ORDER_BEGIN");
check("getBounds", 100, 1, false);
check("getBounds", 100, 2, true);
check("getBounds", 103.3, 3, false);
check("getBounds", 103.3, 4, true);
check("getBounds", 120, 5, false);
check("getBounds", 120, 6, true);
check("getRect", 100, 7, false);
check("getRect", 100, 8, true);
check("getRect", 103.3, 9, false);
check("getRect", 103.3, 10, true);
check("getRect", 120, 11, false);
check("getRect", 120, 12, true);
trace("AVM1_AUTOSIZE_READ_ORDER_END");
