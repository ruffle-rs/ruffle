// Clicks on shapes, clips and buttons used as masks in SWF 5, and what they mask.
var clicks = [
    [70, 80, "Shape as a mask, inside it on the masked button"],
    [120, 80, "Shape as a mask, outside it on the masked button"],
    [250, 80, "Clip as a mask, inside it on the masked button"],
    [430, 80, "Button as a mask, inside it on the masked button"],
    [70, 270, "Clip as a mask with a shape masking a button in it, on both masked buttons"],
    [250, 280, "Shape as a mask, inside it on the masked clip"],
    [430, 280, "Clip as a mask, inside it on the masked clip"]
];

var RADIUS = 6;

// The pixels next to a square's line don't count, since they can hit the line itself.
function label() {
    for (var i = 0; i < clicks.length; i++) {
        if (Math.abs(_root._xmouse - clicks[i][0]) < RADIUS - 1 && Math.abs(_root._ymouse - clicks[i][1]) < RADIUS - 1) {
            return clicks[i][2];
        }
    }
    return "Outside the squares";
}
