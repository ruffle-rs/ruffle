// Checks what `var name;` (DefineLocal2) and `var name = value;`
// (DefineLocal) do when the name already exists somewhere in the scope
// chain, on the timeline and in a function.

_global.globalOnly = "global";
var globalOnly;
trace("timeline, global only: " + globalOnly);
trace("timeline, global only, own: " + this.hasOwnProperty("globalOnly"));

_global.globalThenSet = "global";
var globalThenSet;
globalThenSet = "assigned";
trace("timeline, assigned after var: _global " + _global.globalThenSet + ", own " + this.hasOwnProperty("globalThenSet"));

_global.globalWithValue = "global";
var globalWithValue = "value";
trace("timeline, var with value: _global " + _global.globalWithValue + ", own " + this.hasOwnProperty("globalWithValue"));

MovieClip.prototype.protoOnly = "prototype";
var protoOnly;
trace("timeline, prototype only: " + protoOnly + ", own " + this.hasOwnProperty("protoOnly"));

var withTarget = {withOnly: "with"};
with (withTarget) {
    var withOnly;
}
trace("timeline, with object only: " + this.withOnly + ", own " + this.hasOwnProperty("withOnly"));
trace("timeline, with object only, with object: " + withTarget.withOnly);

var timelineOnly = "timeline";
with (withTarget) {
    var timelineOnly;
}
trace("timeline, in with, timeline var: " + timelineOnly + ", with object: " + withTarget.timelineOnly);

_global.globalInWith = "global";
with (withTarget) {
    var globalInWith;
}
trace("timeline, in with, global: " + globalInWith + ", own " + this.hasOwnProperty("globalInWith") + ", with object: " + withTarget.globalInWith);

var timelineVar = "timeline";
_global.inFunctionGlobal = "global";
function checkInFunction() {
    var timelineVar;
    trace("function, timeline var: " + timelineVar);

    var inFunctionGlobal;
    trace("function, global: " + inFunctionGlobal);
    inFunctionGlobal = "assigned";
}
checkInFunction();

function outer() {
    var outerLocal = "outer";
    var inner = function() {
        var outerLocal;
        trace("nested function, outer local: " + outerLocal);
    };
    inner();
    trace("outer function after inner: " + outerLocal);

    var functionWith = {inWith: "with"};
    with (functionWith) {
        var inWith;
        var notInWith;
    }
    trace("function, in with: " + inWith + ", with object: " + functionWith.inWith);
    trace("function, in with, new: " + typeof notInWith + ", with object has: " + functionWith.hasOwnProperty("notInWith"));
}
outer();
trace("after function, timeline var: " + timelineVar);
trace("after function, global: " + _global.inFunctionGlobal);

_global.CaseTest = "global";
var casetest;
trace("timeline, other case: " + casetest + ", own " + this.hasOwnProperty("casetest"));

trace("timeline, Sound before var sound: " + typeof Sound);
var sound;
trace("timeline, Sound after var sound: " + typeof Sound);
trace("timeline, sound: " + typeof sound);
