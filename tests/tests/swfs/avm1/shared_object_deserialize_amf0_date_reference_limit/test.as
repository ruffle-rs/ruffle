var so = SharedObject.getLocal("AMF0DateReferenceLimit", "/");
var payload = so.data.payload;
var date = payload[65534];

trace("Payload length: " + payload.length);
trace("Final entry type: " + typeof(date));
trace("Final entry is Date: " + (date instanceof Date));
trace("Final timestamp: " + date.getTime());

// Player teardown automatically flushes SharedObjects.
// Detach the oversized fixture before that happens.
so.data.payload = null;
