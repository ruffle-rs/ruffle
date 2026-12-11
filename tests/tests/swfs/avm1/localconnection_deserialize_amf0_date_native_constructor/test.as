// Check what happens when AMF0 Date deserialization uses
// a different native constructor.

var OriginalDate = Date;
var BlurFilter = flash.filters.BlurFilter;

var payload = {
    date: new OriginalDate(1234567890000)
};

var receiver = new LocalConnection();

receiver.onReceiveData = function(received) {
    trace("--- Native non-Date constructor ---");

    var date = received.date;

    trace("Date type: " + typeof(date));
    trace("Date is undefined: " + (date === undefined));
    trace("Date is BlurFilter: " + (date instanceof BlurFilter));

    if (date !== undefined && date !== null) {
        trace("Date blurX: " + date.blurX);

        trace(
            "Original Date getTime: " +
            OriginalDate.prototype.getTime.call(date)
        );
    }
};

trace(
    "LocalConnection connected: " +
    receiver.connect("amf0_native_constructor")
);

// Replace Date only after creating the source value.
_global.Date = BlurFilter;

var sender = new LocalConnection();

sender.send(
    "amf0_native_constructor",
    "onReceiveData",
    payload
);
