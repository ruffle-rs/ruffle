var originalDate = _global.Date;
var scriptDateConstructorCalls = 0;

function ScriptDate() {
    scriptDateConstructorCalls++;
    this.constructorWasCalled = true;
}

ScriptDate.prototype.amf0DatePrototypeMarker =
    "ScriptDate prototype";

function saveDateSharedObject(so) {
    so.data.saved = true;
    so.data.date = new originalDate(2147483647);
    so.flush();
}

function inspectSharedObject(so, label) {
    // A SharedObject load rejected by Flash returns undefined,
    // rather than a SharedObject whose data property is undefined.
    if (so === undefined) {
        trace(label + " is undefined: true");
        return undefined;
    }

    if (so.data === undefined) {
        trace(label + ".data is undefined: true");
        return undefined;
    }

    trace(label + ".saved: " + so.data.saved);
    trace(label + ".hasDate: " + so.data.hasOwnProperty("date"));

    return so.data.date;
}

// Start with a missing global Date binding. On initialization, the
// SharedObject does not exist yet, so this lookup does not deserialize
// a Date. On reload, it exercises deserialization with Date missing.
_global.Date = undefined;

var missingSo = SharedObject.getLocal("DateMissing", "/");
var nonCallableSo;
var scriptDefinedSo;
var missingDate;
var nonCallableDate;
var scriptDefinedDate;
var restoredSo;
var restoredDate;

if (missingSo.data.saved === undefined) {
    trace("--- Initialize SharedObjects ---");

    // These values use the original native constructor, even though
    // the global Date binding is currently undefined.
    saveDateSharedObject(missingSo);

    nonCallableSo = SharedObject.getLocal("DateNonCallable", "/");
    saveDateSharedObject(nonCallableSo);

    scriptDefinedSo = SharedObject.getLocal("DateScriptDefined", "/");
    saveDateSharedObject(scriptDefinedSo);

    trace("DateMissing saved: " + missingSo.data.saved);
    trace("DateNonCallable saved: " + nonCallableSo.data.saved);
    trace("DateScriptDefined saved: " + scriptDefinedSo.data.saved);
} else {
    // Missing global Date binding.
    trace("--- Missing Date binding ---");

    missingDate = inspectSharedObject(missingSo, "Missing");

    trace("Date type: " + typeof(missingDate));
    trace("Date is undefined: " + (missingDate === undefined));

    // Non-callable global Date binding.
    trace("--- Non-callable Date binding ---");

    _global.Date = new Object();

    nonCallableSo = SharedObject.getLocal("DateNonCallable", "/");
    nonCallableDate = inspectSharedObject(nonCallableSo, "Non-callable");

    trace("Date type: " + typeof(nonCallableDate));
    trace("Date is undefined: " + (nonCallableDate === undefined));

    // Script-defined global Date binding.
    trace("--- Script-defined Date binding ---");

    _global.Date = ScriptDate;

    trace("Global Date is ScriptDate: " + (_global.Date === ScriptDate));
    trace("Global Date type: " + typeof(_global.Date));

    scriptDefinedSo = SharedObject.getLocal("DateScriptDefined", "/");
    scriptDefinedDate = inspectSharedObject(scriptDefinedSo, "Script-defined");

    trace("Script-defined result type: " + typeof(scriptDefinedSo));
    trace("Constructor calls: " + scriptDateConstructorCalls);

    // Restore the native Date constructor and retry the same
    // SharedObject lookup. Flash does not cache the rejected load.
    trace("--- Retry after restoring Date ---");

    _global.Date = originalDate;

    restoredSo = SharedObject.getLocal("DateScriptDefined", "/");
    restoredDate = inspectSharedObject(restoredSo, "Restored");

    trace("Restored result type: " + typeof(restoredSo));
    trace("Restored Date type: " + typeof(restoredDate));
    trace("Restored Date is native: " +
        (restoredDate instanceof originalDate));

    if (restoredDate !== undefined && restoredDate !== null) {
        trace("Restored Date timestamp: " +
            originalDate.prototype.getTime.call(restoredDate));
    }
}

_global.Date = originalDate;
