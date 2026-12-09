var OriginalObject = Object;
var OriginalDate = Date;

var getterCalls = 0;
var callbackActive = false;

var storedConstructorCalls = 0;
var returnedConstructorCalls = 0;

function StoredDate() {
    storedConstructorCalls++;

    trace(
        "CONSTRUCTOR StoredDate; callbackActive=" +
        callbackActive
    );

    this.constructorUsed = "stored";
}

StoredDate.prototype.dateSource = "stored binding";


function ReturnedDate() {
    returnedConstructorCalls++;

    trace(
        "CONSTRUCTOR ReturnedDate; callbackActive=" +
        callbackActive
    );

    this.constructorUsed = "getter return";
}

ReturnedDate.prototype.dateSource = "getter return";


var payload = {
    date: new OriginalDate(1234567890000)
};

var receiver = new LocalConnection();

receiver.onReceiveData = function(received) {
    callbackActive = true;

    trace("--- Mutating Date getter ---");

    var date = received.date;

    trace("Getter calls: " + getterCalls);
    trace("Date type: " + typeof(date));

    if (date !== undefined && date !== null) {
        trace("Date prototype source: " + date.dateSource);

        trace(
            "Constructor already ran: " +
            date.hasOwnProperty("constructorUsed")
        );
    }

    callbackActive = false;
};

trace(
    "LocalConnection connected: " +
    receiver.connect("amf0_mutating_date_getter")
);

// Install a getter that replaces itself with a data property.
_global.Date = ReturnedDate;

var getterInstalled = OriginalObject.prototype.addProperty.call(
    _global,
    "Date",
    function() {
        getterCalls++;

        trace("GLOBAL Date getter invoked: " + getterCalls);

        var deleted = delete _global.Date;

        trace("Deleted getter property: " + deleted);

        _global.Date = StoredDate;

        return ReturnedDate;
    },
    null
);

trace("Getter installed: " + getterInstalled);

var sender = new LocalConnection();

sender.send(
    "amf0_mutating_date_getter",
    "onReceiveData",
    payload
);
