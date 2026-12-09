var OriginalDate = Date;
var payload = {
    a: new OriginalDate(1000),
    b: new OriginalDate(2000),
    c: new OriginalDate(3000),
    d: new OriginalDate(4000)
};
var keys = "";
for (var k in payload) {
    keys += k;
}
trace("sender enumeration: " + keys);
var calls = 0;
var got;
var recursionTestStarted = false;
var recursiveDateConstructorCalls = 0;

function ScriptDate() {
    calls++;
    this.idx = calls;
    trace("CONSTRUCTOR " + calls + " time=" + OriginalDate.prototype.getTime.call(this));
    if (calls == 3) {
        throw "ctor error 3";
    }
}

function recurseDateConstructor() {
    recurseDateConstructor();
}

function RecursiveDate() {
    recursiveDateConstructorCalls++;
    trace("RECURSIVE Date constructor " + recursiveDateConstructorCalls);
    recurseDateConstructor();
    trace("RECURSIVE Date constructor returned");
}

var receiver = new LocalConnection();
receiver.onReceiveData = function(received) {
    if (recursionTestStarted) {
        trace("recursive callback, constructor calls=" + recursiveDateConstructorCalls);
    } else {
        got = received;
        var rk = "";
        for (var k in received) {
            rk += k;
        }
        trace("callback, calls=" + calls + " receiver enumeration: " + rk);
    }
};

trace("connected=" + receiver.connect("zz_ctor_throw"));
_global.Date = ScriptDate;

var sender = new LocalConnection();
sender.send("zz_ctor_throw", "onReceiveData", payload);

var ticks = 0;
_root.onEnterFrame = function() {
    ticks++;
    if (ticks == 10 && !recursionTestStarted) {
        trace("after: calls=" + calls);
        trace("a.idx=" + got.a.idx + " b.idx=" + got.b.idx + " c.idx=" + got.c.idx + " d.idx=" + got.d.idx);
        recursionTestStarted = true;
        _global.Date = RecursiveDate;
        ticks = 0;
        sender.send("zz_ctor_throw", "onReceiveData", payload);
    } else if (ticks == 2 && recursionTestStarted) {
        // This must not execute: a non-ThrownValue AVM1 error halts the VM.
        trace("AVM1 continued after recursive Date constructor");
        delete _root.onEnterFrame;
    }
};
