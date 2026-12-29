// Tests how LoadVars.decode parses strings, what it does with arguments of
// other types, and how it sets the properties. Also tests how LoadVars.toString
// encodes the properties, and how the default LoadVars.onData uses decode.
var sources = [
    "", "a", "a=", "=a", "=", "&", "&&", "a&b", "a=1&b=2", "&a=1&", "a=1&&b=2", "a==1", "a=1=2", "a=1&a=2", "a=1;b=2", "?a=1",
    "a b=c d", " a = 1 ", "a+b=c+d", "a%20b=c%20d", "a%2Bb=%2B", "%61=%62", "a=%26b%3D1", "a=%", "a=%4", "a=%4g", "a=%zz1", "a=%%41",
    "a=%00", "a=%00b", "a=b%00c", "a%00b=c", "a=%C3%A9", "a=%c3%a9", "a=%E9", "a=%C3", "a=%F0%9F%98%80", "a=%u0105",
    "a=" + String.fromCharCode(0x105), "a=1\r\nb=2", "a=1\n&b=2", "\na=1",
    "a=%0D%0A", "a.b=1", "a[0]=1", "0=a&1=b", "a=\"b\"", "a='b'", "a=<b>", "a=undefined", "toString=1&a=1", "loaded=1"
];

function dump(target) {
    var keys = [];
    for (var key in target) {
        keys.push(key);
    }
    var result = [];
    for (var i = keys.length - 1; i >= 0; i--) {
        var value = target[keys[i]];
        result.push(quote(keys[i]) + ": " + (typeof value == "string" ? quote(value) : typeof value));
    }
    return "{" + result.join(", ") + "}";
}

function quote(string) {
    return "[" + escape(string) + "]";
}

trace("// decode");
for (var i = 0; i < sources.length; i++) {
    var vars = new LoadVars();
    var result = vars.decode(sources[i]);
    // Called this way, because the property may be overwritten
    trace(quote(sources[i]) + ": " + typeof result + ", " + dump(vars) + ", " + LoadVars.prototype.toString.call(vars));
}

trace("// arguments");
var names = ["undefined", "null", "5", "true", "{}", "[\"a=1\", \"b=2\"]", "noisy"];
var values = [undefined, null, 5, true, {}, ["a=1", "b=2"], {toString: function() { trace("toString called"); return "a=1"; }}];
for (var i = 0; i < values.length; i++) {
    vars = new LoadVars();
    result = vars.decode(values[i]);
    trace(names[i] + ": " + typeof result + ", " + dump(vars));
}
vars = new LoadVars();
result = vars.decode();
trace("no arguments: " + typeof result + ", " + dump(vars));

trace("// existing properties");
vars = new LoadVars();
vars.a = "old";
vars.b = "old";
vars.addProperty("c", function() { return "getter"; }, function(value) { trace("setter called with " + value); });
vars.watch("d", function(name, oldValue, newValue) {
    trace("watcher called with " + newValue);
    return "watched";
});
vars.decode("a=new&c=new&d=new");
trace(dump(vars));
vars = new LoadVars();
trace("__proto__ before: " + typeof vars.__proto__ + ", " + (vars instanceof LoadVars));
vars.decode("__proto__=1&a=1");
trace("__proto__ after: " + typeof vars.__proto__ + ", " + (vars instanceof LoadVars) + ", " + dump(vars));

trace("// other objects");
var other = {};
other.decode = LoadVars.prototype.decode;
trace("object: " + typeof other.decode("a=1") + ", " + other.a);
_root.createEmptyMovieClip("clip", 1);
clip.decode = LoadVars.prototype.decode;
trace("clip: " + typeof clip.decode("a=1&_x=5") + ", " + clip.a + ", " + clip._x);

trace("// toString");
vars = new LoadVars();
vars["a b"] = "c d";
vars["&"] = "=";
vars.special = "+%" + String.fromCharCode(0x105) + "\n*-._~!'()";
vars.number = 1.5;
vars.array = [1, 2];
vars.object = {};
vars.undef = undefined;
vars.nul = null;
vars.fun = function() {};
vars.noisy = {toString: function() { trace("toString called"); return "noisy"; }};
trace(vars.toString());

trace("// onData");
names = ["a=1", "empty", "undefined", "null", "5"];
values = ["a=1", "", undefined, null, 5];
for (var i = 0; i < values.length; i++) {
    vars = new LoadVars();
    vars.onLoad = function(success) {
        trace("onLoad: " + success + ", loaded: " + typeof this.loaded);
    };
    vars.onData(values[i]);
    trace(names[i] + ": " + dump(vars) + ", loaded: " + typeof vars.loaded);
}
