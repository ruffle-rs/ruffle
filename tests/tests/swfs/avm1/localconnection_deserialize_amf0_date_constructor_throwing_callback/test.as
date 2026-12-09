// Check whether Flash invokes a deferred AMF0 Date constructor when the
// receiving LocalConnection callback throws.
var OriginalDate = Date;
var payload = {
    date: new OriginalDate(1234567890000)
};

var scriptDateConstructorCalls = 0;

function ScriptDate() {
    scriptDateConstructorCalls++;
    trace("CONSTRUCTOR ScriptDate; argc=" + arguments.length);
    this.scriptDateConstructorWasCalled = true;
}

ScriptDate.prototype.scriptDatePrototypeMarker = "ScriptDate prototype";

var receiver = new LocalConnection();
receiver.onReceiveData = function(received) {
    trace("--- Throwing LocalConnection callback ---");
    trace("Date type: " + typeof(received.date));
    trace("Date prototype marker: " + received.date.scriptDatePrototypeMarker);
    trace("Constructor calls inside callback: " + scriptDateConstructorCalls);
    trace("Constructor marker inside callback: " + received.date.scriptDateConstructorWasCalled);
    throw "Intentional LocalConnection callback exception";
};

trace("LocalConnection connected=" + receiver.connect("amf0_throwing_date_constructor"));
_global.Date = ScriptDate;

var sender = new LocalConnection();
sender.send("amf0_throwing_date_constructor", "onReceiveData", payload);
trace("LocalConnection send returned");
