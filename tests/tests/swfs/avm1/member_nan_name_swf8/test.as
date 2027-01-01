// How Flash Player converts NaN when it is used as the name of a property or
// variable. Flash uses the name "0" for SWF 7 only, and "NaN" otherwise.

function clearVars() {
    delete this["0"];
    delete this["NaN"];
}

var nan = Math.sqrt(-1);
trace("// typeof nan, isNaN(nan), String(nan), nan.toString(), '' + nan");
trace(typeof nan);
trace(isNaN(nan));
trace(String(nan));
trace(nan.toString());
trace("" + nan);

this["0"] = function() { return "fn-0"; };
this["NaN"] = function() { return "fn-NaN"; };
trace("// CallFunction");
trace(eval("nan")());
this["0"] = "var-0";
this["NaN"] = "var-NaN";
trace("// GetVariable");
trace(eval(nan));
clearVars();

set(nan, "setvar");
trace("// SetVariable: this['0'], this['NaN']");
trace(this["0"]);
trace(this["NaN"]);
clearVars();

// DefineLocal <nan> = "deflocal" (on the timeline, outside of functions)
@PCode {
    Push "nan"
    GetVariable
    Push "deflocal"
    DefineLocal
}
trace("// DefineLocal: this['0'], this['NaN']");
trace(this["0"]);
trace(this["NaN"]);
clearVars();

// initObj = { <nan>: "initobj" }
@PCode {
    Push "initObj", "nan"
    GetVariable
    Push "initobj", 1
    InitObject
    SetVariable
}
trace("// InitObject: o['0'], o['NaN']");
trace(initObj["0"]);
trace(initObj["NaN"]);

this["0"] = "var-0";
this["NaN"] = "var-NaN";
delete eval("nan");
trace("// Delete2: this['0'], this['NaN']");
trace(this["0"]);
trace(this["NaN"]);
clearVars();

var k = {};
k["0"] = function() { this.v = "k-0"; };
k["NaN"] = function() { this.v = "k-NaN"; };
var newObj = new k[nan]();
trace("// NewMethod: new k[nan]().v");
trace(newObj.v);

var u;
var a = [10, 20];
trace("// GetMember: a[u - 1], a[nan]");
trace(a[u - 1]);
trace(a[nan]);
trace("// GetMember: a[1.5], a[-1], a[Infinity], a[-Infinity], a['NaN']");
trace(a[1.5]);
trace(a[-1]);
trace(a[1 / 0]);
trace(a[-1 / 0]);
trace(a["NaN"]);
trace("// GetMember: a[new Number(nan)]");
trace(a[new Number(nan)]);

var b = [10, 20];
b["NaN"] = "nan-prop";
trace("// GetMember with a 'NaN' property: b[nan]");
trace(b[nan]);

var o = {};
o[0] = "zero";
o["1.5"] = "one-point-five";
trace("// GetMember on an object: o[nan], o[1.5]");
trace(o[nan]);
trace(o[1.5]);

var c = [10, 20];
c[nan] = "x";
trace("// SetMember: c[nan] = 'x'; c[0], c['NaN'], c.length");
trace(c[0]);
trace(c["NaN"]);
trace(c.length);

var d = [];
d[nan] = "x";
trace("// SetMember on an empty array: d[nan] = 'x'; d.length, d[0]");
trace(d.length);
trace(d[0]);

var e = {};
e["0"] = "e-0";
e["NaN"] = "e-NaN";
delete e[nan];
trace("// Delete: delete e[nan]; e['0'], e['NaN']");
trace(e["0"]);
trace(e["NaN"]);

var m = {};
m["0"] = function() { return "m-0"; };
m["NaN"] = function() { return "m-NaN"; };
trace("// CallMethod: m[nan]()");
trace(m[nan]());

var h0 = {};
h0["0"] = 1;
var hn = {};
hn["NaN"] = 1;
trace("// hasOwnProperty(nan) with '0', with 'NaN'");
trace(h0.hasOwnProperty(nan));
trace(hn.hasOwnProperty(nan));
trace("// isPropertyEnumerable(nan) with '0', with 'NaN'");
trace(h0.isPropertyEnumerable(nan));
trace(hn.isPropertyEnumerable(nan));

var ap = {};
ap.addProperty(nan, function() { return "getter"; }, null);
trace("// addProperty(nan, ...): ap['0'], ap['NaN']");
trace(ap["0"]);
trace(ap["NaN"]);

var watchLog = function(name, oldValue, newValue) {
    trace("watch called for '" + name + "'");
    return newValue;
};

var w = {};
w["0"] = 0;
w["NaN"] = 0;
w.watch(nan, watchLog);
trace("// watch(nan, ...): set w['0'], then w['NaN']");
w["0"] = 1;
w["NaN"] = 1;

var uw = {};
uw["0"] = 0;
uw["NaN"] = 0;
uw.watch("0", watchLog);
uw.watch("NaN", watchLog);
uw.unwatch(nan);
trace("// unwatch(nan) after watching both: set uw['0'], then uw['NaN']");
uw["0"] = 1;
uw["NaN"] = 1;

var holder = this.createEmptyMovieClip("nan_holder", 10);
holder.createEmptyMovieClip("0", 1);
trace("// clip child named '0': typeof holder[nan], holder[nan] == holder['0']");
trace(typeof holder[nan]);
trace(holder[nan] == holder["0"]);

function keys(o) {
    var r = [];
    for (var k in o) {
        r.push(k);
    }
    r.sort();
    return r.join(",");
}

trace("// other numbers as names: o[x] = 1, then the keys of o");
var xs = [-0, 0.5, 1e21, 1e-7, 4294967296, -2147483649, 0.1 + 0.2, 1 / 0, -1 / 0, -1];
for (var i = 0; i < xs.length; i++) {
    var xo = {};
    xo[xs[i]] = 1;
    trace(xs[i] + " -> " + keys(xo));
}

trace("// NaN from different sources: o[x] = 1, then the keys of o");
var nans = [0 / 0, Number("x"), -(0 / 0), parseInt("x"), (1 / 0) - (1 / 0), u * 2, Math.min(1, nan)];
for (var i = 0; i < nans.length; i++) {
    var no = {};
    no[nans[i]] = 1;
    trace(i + ": " + keys(no));
}

holder.removeMovieClip();

trace("// createEmptyMovieClip(nan): _name, typeof this['0'], this['NaN']");
var c1 = this.createEmptyMovieClip(nan, 20);
trace(c1._name);
trace(typeof this["0"]);
trace(typeof this["NaN"]);
c1.removeMovieClip();

trace("// createTextField(nan): typeof this['0'], this['NaN']");
this.createTextField(nan, 21, 0, 0, 10, 10);
trace(typeof this["0"]);
trace(typeof this["NaN"]);
this["0"].removeTextField();
this["NaN"].removeTextField();

trace("// clip._name = nan");
var c2 = this.createEmptyMovieClip("named", 22);
c2._name = nan;
trace(c2._name);
c2.removeMovieClip();

trace("// clip.duplicateMovieClip(nan, depth): typeof this['0'], this['NaN']");
var c3 = this.createEmptyMovieClip("orig", 23);
c3.duplicateMovieClip(nan, 24);
trace(typeof this["0"]);
trace(typeof this["NaN"]);
this["0"].removeMovieClip();
this["NaN"].removeMovieClip();

trace("// duplicateMovieClip(clip, nan, depth) (CloneSprite): typeof this['0'], this['NaN']");
duplicateMovieClip(c3, nan, 25);
trace(typeof this["0"]);
trace(typeof this["NaN"]);
this["0"].removeMovieClip();
this["NaN"].removeMovieClip();
c3.removeMovieClip();

// Target paths keep the name "NaN", even in SWF 7.
trace("// GetProperty, SetProperty and tellTarget with a NaN target");
var t0 = this.createEmptyMovieClip("0", 30);
var tn = this.createEmptyMovieClip("NaN", 31);
t0._x = 1;
tn._x = 2;
@PCode {
    Push "gp", "nan"
    GetVariable
    Push 0
    GetProperty
    SetVariable
    Push "nan"
    GetVariable
    Push 1, 7
    SetProperty
}
trace("getProperty(nan, _x): " + gp);
trace("setProperty(nan, _y, 7): " + t0._y + " " + tn._y);
tellTarget (nan) {
    trace("tellTarget(nan): " + _x);
}
t0.removeMovieClip();
tn.removeMovieClip();

trace("// ASSetPropFlags(o, nan, 1): keys");
var f = {};
f["0"] = 1;
f["NaN"] = 1;
f["x"] = 1;
ASSetPropFlags(f, nan, 1);
trace(keys(f));

trace("// Enumerate: for-in over the variable named nan");
this["0"] = {a: 1};
this["NaN"] = {b: 1};
var enumNames = "";
@PCode {
    Push "nan"
    GetVariable
    Enumerate
enumLoop:
    StoreRegister 0
    Push null
    Equals2
    If enumEnd
    Push "enumNames", "enumNames"
    GetVariable
    Push register0
    Add2
    SetVariable
    Jump enumLoop
enumEnd:
}
trace(enumNames);
clearVars();

trace("// DefineLocal2 <nan> on the timeline: this.hasOwnProperty('0')");
@PCode {
    Push "nan"
    GetVariable
    DefineLocal2
}
trace(this.hasOwnProperty("0"));
clearVars();

trace("// broadcastMessage(nan)");
var caster = {};
AsBroadcaster.initialize(caster);
var listener = {};
listener["0"] = function() { trace("listener '0' called"); };
listener["NaN"] = function() { trace("listener 'NaN' called"); };
caster.addListener(listener);
caster.broadcastMessage(nan);

trace("// sortOn(nan), sortOn([nan]): id of the first element");
var recA = {id: "a"};
recA["0"] = 2;
recA["NaN"] = 1;
var recB = {id: "b"};
recB["0"] = 1;
recB["NaN"] = 2;
var recs = [recA, recB];
recs.sortOn(nan, Array.NUMERIC);
trace(recs[0].id);
recs = [recA, recB];
recs.sortOn([nan], Array.NUMERIC);
trace(recs[0].id);

trace("// done");
