Object.className = "Object";
Function.className = "Function";

function traceConstructor(o, name) {
    trace(name + '.hasOwnProperty("constructor"): ' + o.hasOwnProperty("constructor"));
    if (o.constructor !== undefined)
        trace(name + '.constructor: ' + o.constructor.className);
    trace(name + '.hasOwnProperty("__constructor__"): ' + o.hasOwnProperty("__constructor__"));
    if (o.__constructor__ !== undefined)
        trace(name + '.__constructor__: ' + o.__constructor__.className);
}

trace("//function SuperClass() {}");
function SuperClass() {
}
SuperClass.className = "SuperClass";
traceConstructor(SuperClass, "SuperClass");
traceConstructor(SuperClass.prototype, "SuperClass.prototype");

trace("//sub_prototype = new SuperClass();")
var sub_prototype = new SuperClass();

traceConstructor(sub_prototype, "sub_prototype");

trace("//function SubClass() {}");
function SubClass() {
}
SubClass.className = "SubClass";
traceConstructor(SubClass, "SubClass");

trace("//SubClass.prototype = sub_prototype;");
SubClass.prototype = sub_prototype;
traceConstructor(SubClass, "SubClass");

trace("//sc_instance = new SubClass();");
var sc_instance = new SubClass();
traceConstructor(sc_instance, "sc_instance");

// This is subtly different than the above.
trace("//SubClass extends SuperClass;")
@PCode {
    Push "SubClass"
    GetVariable
    Push "SuperClass"
    GetVariable
    Extends
}

traceConstructor(SubClass.prototype, "SubClass.prototype");

trace("//sc_instance = new SubClass();");
var sc_instance = new SubClass();
traceConstructor(sc_instance, "sc_instance");


fscommand("quit");
