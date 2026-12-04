// Assigns out-of-range, fractional and non-finite multipliers and offsets to
// transform.colorTransform and to Color.setTransform, then reads them back.
// Also applies wrapped values with BitmapData.colorTransform and
// BitmapData.draw to a 1x1 bitmap and traces the resulting red channel.

var mc = _root.createEmptyMovieClip("mc", _root.getNextHighestDepth());

function roundTrip(ct) {
    mc.transform.colorTransform = ct;
    return mc.transform.colorTransform;
}

var multipliers = [
    1, 0.001, -0.001, -3.3, 127.99, 128, 200, 255, 256, 300, -128, -129,
    8388607.99, 8388608, -8388609, 1e10, -1e10, 1e300, NaN, Infinity, -Infinity
];
for (var i = 0; i < multipliers.length; i++) {
    var m = multipliers[i];
    var mct = new flash.geom.ColorTransform();
    mct.redMultiplier = m;
    trace("redMultiplier " + m + " -> " + roundTrip(mct).redMultiplier);
}

var offsets = [
    10.7, -10.7, 255, 256, 32767, 32768, 40000, -32768, -32769, -40000, 65536, 65537,
    2147483647, 2147483647.5, 2147483648, 4294967301, -2147483649, 1e10, 1e300, NaN, Infinity, -Infinity
];
for (var i = 0; i < offsets.length; i++) {
    var o = offsets[i];
    var oct = new flash.geom.ColorTransform();
    oct.redOffset = o;
    trace("redOffset " + o + " -> " + roundTrip(oct).redOffset);
}

trace("all " + roundTrip(new flash.geom.ColorTransform(200, -129, 300, 128.5, 40000, -40000, 65537, 32768)));

var color = new Color(mc);
for (var i = 0; i < multipliers.length; i++) {
    var m = multipliers[i] * 100;
    color.setTransform({ra: m});
    trace("Color ra " + m + " -> " + color.getTransform().ra);
}
for (var i = 0; i < offsets.length; i++) {
    var o = offsets[i];
    color.setTransform({rb: o});
    trace("Color rb " + o + " -> " + color.getTransform().rb);
}

var bitmap = new flash.display.BitmapData(1, 1, false, 8421504);

function bitmapRed(ct, draw) {
    bitmap.fillRect(bitmap.rectangle, 8421504);

    if (draw) {
        var source = new flash.display.BitmapData(1, 1, false, 8421504);
        bitmap.draw(source, new flash.geom.Matrix(), ct);
    } else {
        bitmap.colorTransform(bitmap.rectangle, ct);
    }

    return Math.floor(bitmap.getPixel(0, 0) / 65536);
}

var bitmapCases = [
    [1, 40000], [1, 65537], [1, 2147483647.5], [257, 0], [-255, 0]
];
for (var i = 0; i < bitmapCases.length; i++) {
    var c = bitmapCases[i];
    var multiplier = c[0];
    var offset = c[1];
    var bct = new flash.geom.ColorTransform(multiplier, 1, 1, 1, offset, 0, 0, 0);
    trace("BitmapData colorTransform " + multiplier + " " + offset + " -> red " + bitmapRed(bct, false));
    trace("BitmapData draw " + multiplier + " " + offset + " -> red " + bitmapRed(bct, true));
}
