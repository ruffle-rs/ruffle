# AMF0 Date deserialization edge cases

`localhost/test2` is a raw AMF0 remoting response containing a native Date. Each Date-binding scenario uses a fresh `NetConnection`, so each request uses the first response URI (`/1`); this keeps the request log focused on Date deserialization rather than response-ID sequencing across separate HTTP requests.

The ActionScript first receives the response with the built-in `Date` global, then replaces `_global.Date` with a script-defined constructor. The callback records the object's prototype and pre-constructor state. The next responder records the constructor state after the earlier `onResult` callback has returned. The final request throws from `onResult` to measure whether Flash invokes the deferred script-defined Date constructor after a failing callback.

The test also checks non-callable, native non-Date, and missing `Date` bindings. The separate `localconnection_deserialize_date_invalid_binding` test covers missing and non-callable Date bindings during LocalConnection deserialization.

For manual Flash Player testing, rebuild `test.swf` from `test.as` with the configured Rascal compiler, then run `python3 server.py` from this directory before opening the SWF. The existing `server.py` and `localhost/test2` fixture serve all requests; no new server or response fixture is needed.
