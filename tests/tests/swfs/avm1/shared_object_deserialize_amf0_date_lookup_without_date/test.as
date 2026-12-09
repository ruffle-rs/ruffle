var OriginalObject = Object;
var OriginalDate = Date;

var dateGetterCalls = 0;

_global.Date = OriginalDate;

var getterInstalled = OriginalObject.prototype.addProperty.call(
    _global,
    "Date",
    function() {
        dateGetterCalls++;

        trace("GLOBAL Date getter invoked");

        return OriginalDate;
    },
    null
);

trace("Date getter installed: " + getterInstalled);

var so = SharedObject.getLocal("AMF0WithoutDate", "/");

if (so.data.saved === undefined) {
    trace("--- Initialize SharedObject ---");

    so.data.saved = true;
    so.data.payload = "No Date values";

    so.flush();
} else {
    trace("--- Reload SharedObject ---");
}

trace("Saved: " + so.data.saved);
trace("Payload: " + so.data.payload);
trace("Date getter calls: " + dateGetterCalls);
