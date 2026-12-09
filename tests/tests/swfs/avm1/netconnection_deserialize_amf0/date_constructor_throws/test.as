// Check how NetConnection handles exceptions and VM errors from deferred AMF0
// Date constructors. The server returns three Date values.

trace("--- Starting deferred AMF0 Date constructor throw test ---");

var stringConstructorCalls = 0;
var errorConstructorCalls = 0;
var recursiveDateConstructorCalls = 0;
var stringReceived;
var errorReceived;
var phase = 0;
var ticks = 0;

function StringThrowDate() {
    stringConstructorCalls++;
    trace("STRING Date constructor " + stringConstructorCalls);
    if (stringConstructorCalls == 2) {
        throw "ctor error 2";
    }
    this.constructorWasCalled = true;
}

StringThrowDate.prototype.scriptDatePrototypeMarker = "StringThrowDate prototype";

function ErrorThrowDate() {
    errorConstructorCalls++;
    trace("ERROR Date constructor " + errorConstructorCalls);
    if (errorConstructorCalls == 2) {
        throw new Error("ctor error obj");
    }
    this.constructorWasCalled = true;
}

ErrorThrowDate.prototype.scriptDatePrototypeMarker = "ErrorThrowDate prototype";

function recurseDateConstructor() {
    recurseDateConstructor();
}

function RecursiveDate() {
    recursiveDateConstructorCalls++;
    trace("RECURSIVE Date constructor " + recursiveDateConstructorCalls);
    recurseDateConstructor();
    trace("RECURSIVE Date constructor returned");
}

var stringResponder = new Object();
stringResponder.onResult = function(received) {
    stringReceived = received;
    trace("--- String-throw NetConnection callback ---");
    trace("Constructor calls inside callback: " + stringConstructorCalls);
    trace("A prototype: " + received.a.scriptDatePrototypeMarker);
    trace("B prototype: " + received.b.scriptDatePrototypeMarker);
    trace("C prototype: " + received.c.scriptDatePrototypeMarker);
    phase = 1;
    ticks = 0;
};

var errorResponder = new Object();
errorResponder.onResult = function(received) {
    errorReceived = received;
    trace("--- Error-throw NetConnection callback ---");
    trace("Constructor calls inside callback: " + errorConstructorCalls);
    trace("A prototype: " + received.a.scriptDatePrototypeMarker);
    trace("B prototype: " + received.b.scriptDatePrototypeMarker);
    trace("C prototype: " + received.c.scriptDatePrototypeMarker);
    phase = 2;
    ticks = 0;
};

var recursiveResponder = new Object();
recursiveResponder.onResult = function(received) {
    trace("--- Recursion-limit NetConnection callback ---");
    trace("Constructor calls inside callback: " + recursiveDateConstructorCalls);
    phase = 3;
    ticks = 0;
};

var stringConnection = new NetConnection();
_global.Date = StringThrowDate;
stringConnection.connect("http://localhost:8000/test1");
trace("String NetConnection connected");
stringConnection.call("test.receiveDates", stringResponder);

var errorConnection;

_root.onEnterFrame = function() {
    if (phase == 1 || phase == 2 || phase == 3) {
        ticks++;
        if (ticks == 2 && phase == 1) {
            // The deferred constructors have run synchronously after onResult.
            trace("--- After string constructor failure ---");
            trace("Constructor calls: " + stringConstructorCalls);
            if (typeof(stringReceived) != "undefined" && typeof(stringReceived.a) != "undefined") {
               trace("A initialized: " + stringReceived.a.constructorWasCalled);
            }
            if (typeof(stringReceived) != "undefined" && typeof(stringReceived.b) != "undefined") {
               trace("B initialized: " + stringReceived.b.constructorWasCalled);
            }
            if (typeof(stringReceived) != "undefined" && typeof(stringReceived.c) != "undefined") {
               trace("C initialized: " + stringReceived.c.constructorWasCalled);
            }

            // Use a separate NetConnection so its response uses transaction 1
            // again. This second request checks throwing an Error object too.
            _global.Date = ErrorThrowDate;
            errorConnection = new NetConnection();
            errorConnection.connect("http://localhost:8000/test1");
            trace("Error NetConnection connected");
            errorConnection.call("test.receiveDates", errorResponder);
            phase = 0;
            ticks = 0;
        } else if (ticks == 2 && phase == 2) {
            trace("--- After Error constructor failure ---");
            trace("Constructor calls: " + errorConstructorCalls);
            if (typeof(errorReceived) != "undefined" && typeof(errorReceived.a) != "undefined") {
               trace("A initialized: " + errorReceived.a.constructorWasCalled);
            }
            if (typeof(errorReceived) != "undefined" && typeof(errorReceived.b) != "undefined") {
               trace("B initialized: " + errorReceived.b.constructorWasCalled);
            }
            if (typeof(errorReceived) != "undefined" && typeof(errorReceived.c) != "undefined") {
               trace("C initialized: " + errorReceived.c.constructorWasCalled);
            }

            // Reuse the same fixture to exercise a non-ThrownValue AVM1 error.
            _global.Date = RecursiveDate;
            recursiveConnection = new NetConnection();
            recursiveConnection.connect("http://localhost:8000/test1");
            trace("Recursive NetConnection connected");
            recursiveConnection.call("test.receiveDates", recursiveResponder);
            phase = 0;
            ticks = 0;
        } else if (ticks == 2 && phase == 3) {
            // This must not execute: a non-ThrownValue AVM1 error halts the VM.
            trace("AVM1 continued after recursive Date constructor");
            delete _root.onEnterFrame;
        }
    }
};
