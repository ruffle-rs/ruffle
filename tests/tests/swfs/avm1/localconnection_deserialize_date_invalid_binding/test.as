// Exercise all three early-return cases in LocalConnection AMF0 Date decoding.
// A Date value is serialized before the global Date binding is replaced.
var OriginalObject = Object;
var OriginalDate = Date;
var sourceDate = new OriginalDate(1234567890000);

var receiver = new LocalConnection();
var sender = new LocalConnection();
var phase = 0;

receiver.onReceiveData = function(received) {
    if (phase == 1) {
        trace("--- LocalConnection with Date = null ---");
        trace("Date type: " + typeof(received.date));
        trace("Date value: " + received.date);

        // Send the next message only after the first one has been decoded,
        // so each message observes a different global Date binding.
        phase = 2;
        _global.Date = {};
        sender.send("amf0_invalid_date_binding", "onReceiveData", { date: sourceDate });
    } else if (phase == 2) {
        trace("--- LocalConnection with Date = {} ---");
        trace("Date type: " + typeof(received.date));
        trace("Date value: " + received.date);

        // Install a getter that throws when AMF0 Date deserialization
        // attempts to resolve the global Date binding.
        trace("--- Installing throwing Date getter ---");
        phase = 3;

        var getterInstalled = OriginalObject.prototype.addProperty.call(
            _global,
            "Date",
            function() {
                trace("GLOBAL Date getter called");
                throw "Date getter failed";
            },
            null
        );

        trace("Date getter installed: " + getterInstalled);
        sender.send("amf0_invalid_date_binding", "onReceiveData", { date: sourceDate });
    } else if (phase == 3) {
        trace("--- LocalConnection with throwing Date getter ---");
        trace("Date type: " + typeof(received.date));
        trace("Date value: " + received.date);

        phase = 4;
    }
};

trace("Connected: " + receiver.connect("amf0_invalid_date_binding"));
_global.Date = null;
phase = 1;
sender.send("amf0_invalid_date_binding", "onReceiveData", { date: sourceDate });
