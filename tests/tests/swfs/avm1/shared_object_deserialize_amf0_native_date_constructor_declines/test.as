var OriginalDate = Date;
var BitmapData = flash.display.BitmapData;

// BitmapData requires width and height.
// Its native constructor returns undefined when called without them.
_global.Date = BitmapData;

var so = SharedObject.getLocal("DateNativeDeclines", "/");

if (so.data.saved === undefined) {
    trace("--- Initialize SharedObject ---");

    so.data.saved = true;
    so.data.date = new OriginalDate(1234567890000);

    so.flush();
} else {
    trace("--- Reload SharedObject ---");

    var date = so.data.date;

    trace("Date type: " + typeof(date));
    trace("Date is undefined: " + (date === undefined));
    trace("Date value: " + date);
}
