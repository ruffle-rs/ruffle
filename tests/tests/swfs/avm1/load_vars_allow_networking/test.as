function arg(name, value) {
    return {
        toString: function() {
            trace("toString: " + name);
            return value;
        },
        valueOf: function() {
            trace("valueOf: " + name);
            return value;
        }
    };
}

function makeVars() {
    var vars = new LoadVars();
    vars.addProperty("probe", function() {
        trace("get: probe");
        return arg("probe", "value");
    }, null);
    return vars;
}

function makeTarget() {
    var vars = new LoadVars();
    vars.addProperty("_bytesLoaded", function() {}, function(value) {
        trace("set: _bytesLoaded = " + value);
    });
    vars.addProperty("_bytesTotal", function() {}, function(value) {
        trace("set: _bytesTotal = " + value);
    });
    vars.addProperty("loaded", function() {}, function(value) {
        trace("set: loaded = " + value);
    });
    return vars;
}

trace("LoadVars.load");
var vars = makeTarget();
trace(vars.load(arg("url", "load.txt")));

trace("LoadVars.send");
var vars = makeVars();
trace(vars.send(arg("url", "send.txt"), arg("window", "_blank"), arg("method", "POST")));

trace("LoadVars.sendAndLoad");
var vars = makeVars();
trace(vars.sendAndLoad(arg("url", "send-and-load.txt"), makeTarget(), arg("method", "POST")));

trace("LoadVars.sendAndLoad with invalid target");
trace(vars.sendAndLoad(arg("url", "invalid-target.txt"), null, arg("method", "POST")));

trace("LoadVars.load without arguments");
trace(vars.load());

trace("LoadVars.send without arguments");
trace(vars.send());

trace("END");
