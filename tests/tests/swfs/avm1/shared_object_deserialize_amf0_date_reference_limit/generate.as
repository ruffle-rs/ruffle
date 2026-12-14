// Reproducing the .sol fixture byte-for-byte requires allowing local
// storage in Flash Player's settings dialog and using a UTC timezone.
var so = SharedObject.getLocal("AMF0DateReferenceLimit", "/");

// Start with a clean SharedObject.
so.clear();

var payload = new Array(65535);

// Fill reference slots 2 through 65535 with ordinary objects.
// Slots 0 and 1 are reserved for SharedObject.data and payload.
for (var i = 0; i < 65534; i++) {
    payload[i] = new Object();
}

// This Date should be encountered after the reference table is full.
payload[65534] = new Date(0);

so.data.payload = payload;

trace("Payload length: " + payload.length);
trace("Flush result: " + so.flush());
