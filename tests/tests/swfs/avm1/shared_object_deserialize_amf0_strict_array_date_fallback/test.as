var OriginalObject = Object;
var OriginalDate = Date;

var dateGetterCalls = 0;
var scriptDateConstructorCalls = 0;

function ScriptDate() {
    scriptDateConstructorCalls++;
    this.scriptDateConstructorWasCalled = true;
}

ScriptDate.prototype.amf0DatePrototypeMarker =
    "ScriptDate prototype";

// Keep ScriptDate as the stored binding. The getter deliberately returns
// the native Date for SharedObject's preflight lookup. The AMF0 Date
// deserializer uses resolve_class, which ignores the getter.
_global.Date = ScriptDate;

var dateGetterInstalled = OriginalObject.prototype.addProperty.call(
    _global,
    "Date",
    function() {
        dateGetterCalls++;
        trace("Date getter: " + dateGetterCalls);
        return OriginalDate;
    },
    null
);

trace("Date getter installed: " + dateGetterInstalled);

var so = SharedObject.getLocal("AMF0StrictArrayDate", "/");

trace("Saved marker: " + so.data.saved);
trace("Date getter calls: " + dateGetterCalls);

var dates = so.data.dates;

trace("Dates type: " + typeof(dates));

if (dates !== undefined && dates !== null) {
    trace("StrictArray length: " + dates.length);

    var date = dates[0];

    trace("Date type: " + typeof(date));
    trace("Date prototype marker: " +
        date.amf0DatePrototypeMarker);
    trace("Date is ScriptDate: " +
        (date instanceof ScriptDate));
    trace("Date getTime type: " + typeof(date.getTime));
    trace("Date constructor own property: " +
        date.hasOwnProperty("scriptDateConstructorWasCalled"));
}

trace("ScriptDate constructor calls: " +
    scriptDateConstructorCalls);
