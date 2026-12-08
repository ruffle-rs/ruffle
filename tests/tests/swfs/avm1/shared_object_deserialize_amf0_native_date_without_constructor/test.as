var OriginalDate = Date;

// Use LoadVars as the Date binding to test a native function without
// a separate native constructor slot.
_global.Date = LoadVars;

var so = SharedObject.getLocal("DateLoadVars", "/");

if (so.data === undefined) {
    trace("SharedObject data is undefined");
} else if (so.data.saved === undefined) {
    trace("--- Initialize SharedObject ---");

    so.data.saved = true;
    so.data.payload = "ordinary fields survive";
    so.data.date = new OriginalDate(1234567890000);

    so.flush();
} else {
    trace("--- Reload SharedObject ---");

    trace("Saved: " + so.data.saved);
    trace("Payload: " + so.data.payload);
    trace("Date property present: " +
        so.data.hasOwnProperty("date"));
}
