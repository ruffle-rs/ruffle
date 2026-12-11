// Test the order in which LocalConnection resolves and initializes AMF0 Date
// values across multiple arguments.
//
// The callback tags each Date object so its constructor can identify which
// original argument it belongs to.
//
// The second pass makes the Date from argument A throw.

var OriginalObject = Object;
var OriginalDate = Date;

var currentPass = "normal";
var throwForA = false;
var dateLookupIndex = 0;
var constructorCalls = 0;

// Each constructor records both its own identity and the original argument
// whose Date object it was assigned to.
function recordDateConstructor(constructorName) {
    constructorCalls++;

    trace(
        "CONSTRUCTOR " + constructorName +
        "; argument=" + this.argumentLabel +
        "; pass=" + currentPass
    );

    if (throwForA && this.argumentLabel == "A") {
        throw "Date A constructor error";
    }
}

function DateA() {
    recordDateConstructor.call(this, "A");
}
DateA.prototype.lookupLabel = "A";

function DateX() {
    recordDateConstructor.call(this, "X");
}
DateX.prototype.lookupLabel = "X";

function DateY() {
    recordDateConstructor.call(this, "Y");
}
DateY.prototype.lookupLabel = "Y";

function DateC() {
    recordDateConstructor.call(this, "C");
}
DateC.prototype.lookupLabel = "C";

var dateConstructorLookup = [
    { label: "C", ctor: DateC },
    { label: "Y", ctor: DateY },
    { label: "X", ctor: DateX },
    { label: "A", ctor: DateA }
];

function getDateConstructor() {
    var index = dateLookupIndex++;

    if (index >= dateConstructorLookup.length) {
        trace("UNEXPECTED Date lookup: " + index);
        return undefined;
    }

    var entry = dateConstructorLookup[index];

    trace(
        "GLOBAL Date getter " + entry.label +
        "; pass=" + currentPass
    );

    return entry.ctor;
}

// Construct the source values using the native Date constructor before
// replacing the global binding.
var dateA = new OriginalDate(1000);
var dateX = new OriginalDate(2000);
var dateY = new OriginalDate(3000);
var dateC = new OriginalDate(4000);

var nestedDates = {
    x: dateX,
    y: dateY
};

// Install the script-visible Date getter.
_global.Date = DateA;

var dateGetterInstalled = OriginalObject.prototype.addProperty.call(
    _global,
    "Date",
    getDateConstructor,
    null
);

trace("Date getter installed=" + dateGetterInstalled);

var receiver = new LocalConnection();

receiver.onReceiveData = function(receivedA, receivedNested, receivedC) {
    trace("--- CALLBACK " + currentPass + " ---");
    trace("Constructor calls inside callback=" + constructorCalls);

    // Verify that each argument received the prototype selected for its
    // original Date value.
    trace("Date A lookup label=" + receivedA.lookupLabel);
    trace("Date X lookup label=" + receivedNested.x.lookupLabel);
    trace("Date Y lookup label=" + receivedNested.y.lookupLabel);
    trace("Date C lookup label=" + receivedC.lookupLabel);

    // Identify the original argument associated with each deferred Date.
    receivedA.argumentLabel = "A";
    receivedNested.x.argumentLabel = "X";
    receivedNested.y.argumentLabel = "Y";
    receivedC.argumentLabel = "C";
};

trace(
    "LocalConnection connected=" +
    receiver.connect("amf0_date_argument_order")
);

var sender = new LocalConnection();

function sendTest(pass, shouldThrow) {
    currentPass = pass;
    throwForA = shouldThrow;
    dateLookupIndex = 0;
    constructorCalls = 0;

    trace("--- SEND " + pass + " ---");

    sender.send(
        "amf0_date_argument_order",
        "onReceiveData",
        dateA,
        nestedDates,
        dateC
    );
}

// First verify the complete constructor order.
sendTest("normal", false);

// Then verify throwing while initializing argument A.
var ticks = 0;

_root.onEnterFrame = function() {
    ticks++;

    if (ticks == 10) {
        sendTest("throwing", true);
    }
};
