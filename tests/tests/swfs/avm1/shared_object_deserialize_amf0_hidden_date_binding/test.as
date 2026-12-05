// Check whether SharedObject AMF0 deserialization can resolve Date after the
// SWF has hidden the global property with ASSetPropFlags.
var OriginalDate = Date;

ASSetPropFlags(_global, "Date", 0x4000);

var so = SharedObject.getLocal("DateScriptDefined", "/");
trace("SharedObject saved: " + so.data.saved);
trace("Has Date property: " + so.data.hasOwnProperty("date"));

var date = so.data.date;
trace("Date type: " + typeof(date));
trace("Date is native: " + (date instanceof OriginalDate));
// In AVM1, calling the native getter on a non-Date returns undefined rather
// than throwing, so this also makes the hidden-binding fallback observable.
trace("Date getTime: " + OriginalDate.prototype.getTime.call(date));
