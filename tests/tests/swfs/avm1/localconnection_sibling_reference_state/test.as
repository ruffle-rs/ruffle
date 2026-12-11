// LocalConnection resolves references across sibling properties, so both
// references to the shared Date should deserialize as objects.
var sharedDate = new Date(1672531200000);
var payload = new Object();
payload.first = sharedDate;
payload.second = sharedDate;

var receiver = new LocalConnection();
receiver.onReceiveData = function(received) {
    var firstIsUndefined = received.first === undefined;
    var secondIsUndefined = received.second === undefined;
    var firstIsSecond = received.first === received.second;

    trace("First type: " + typeof(received.first));
    trace("Second type: " + typeof(received.second));
    trace("Exactly one sibling reference is undefined: " +
        (firstIsUndefined != secondIsUndefined));
    trace("First and second are equivalent: " + firstIsSecond);

    var survivingDate = firstIsUndefined ? received.second : received.first;
    trace("Surviving Date: " + survivingDate.getTime());
};

trace("Connected: " + receiver.connect("sibling_reference_state"));

var sender = new LocalConnection();
sender.send("sibling_reference_state", "onReceiveData", payload);
