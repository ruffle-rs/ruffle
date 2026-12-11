function RegisteredReferenceObject() {
    this.marker = "typed";
}

Object.registerClass(
    "com.ruffle.LocalConnectionReferenceObject",
    RegisteredReferenceObject
);

var receiver = new LocalConnection();

receiver.onReceiveData = function(
    objectOne,
    objectTwo,
    arrayOne,
    arrayTwo,
    parent,
    child,
    nested,
    typedHolder,
    typedOne,
    typedTwo
) {
    trace("--- Top-Level Object References ---");
    trace("Same object: " + (objectOne === objectTwo));

    trace("--- Top-Level Array References ---");
    trace("Same array: " + (arrayOne === arrayTwo));

    trace("--- References Across Arguments ---");
    trace("Parent child matches separate argument: " +
        (parent.child === child));

    trace("--- Nested Array References ---");
    trace("Nested array properties share identity: " +
        (nested.first === nested.second));

    trace("Repeated object references in array: " +
        (nested.first[0] === nested.first[1]));

    trace("Nested array self-reference: " +
        (nested.first[2] === nested.first));

    trace("--- Typed Object References ---");
    trace("Nested typed object references share identity: " +
        (typedHolder.first === typedHolder.second));

    trace("Top-level typed object references share identity: " +
        (typedOne === typedTwo));

    trace("Typed object marker: " + typedOne.marker);
};

trace("Connected: " +
    receiver.connect("shared_reference_table"));

var sharedObject = new Object();
sharedObject.marker = "shared";

var sharedArray = new Array();
sharedArray[0] = sharedObject;
sharedArray[1] = sharedObject;
sharedArray[2] = sharedArray;

var parent = new Object();
parent.child = sharedObject;

var nested = new Object();
nested.first = sharedArray;
nested.second = sharedArray;

var typedObject = new RegisteredReferenceObject();

var typedHolder = new Object();
typedHolder.first = typedObject;
typedHolder.second = typedObject;

var sender = new LocalConnection();

sender.send(
    "shared_reference_table",
    "onReceiveData",
    sharedObject,
    sharedObject,
    sharedArray,
    sharedArray,
    parent,
    sharedObject,
    nested,
    typedHolder,
    typedObject,
    typedObject
);
