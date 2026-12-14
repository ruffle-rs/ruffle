// LocalConnection resolves references across sibling properties, so both
// references to the shared Date should deserialize as objects.
var sharedDate = new Date(1672531200000);
var payload = new Object();
payload.first = sharedDate;
payload.second = sharedDate;

var receiver = new LocalConnection();
receiver.onReceiveData = function(received) {
    trace("First type: " + typeof(received.first));
    trace("Second type: " + typeof(received.second));
    trace("First Date timestamp: " + received.first.getTime());
    trace("Second Date timestamp: " + received.second.getTime());
    trace("First and second are identical: " +
        (received.first === received.second));
};

trace("Connected: " + receiver.connect("sibling_reference_state"));

var sender = new LocalConnection();
sender.send("sibling_reference_state", "onReceiveData", payload);
