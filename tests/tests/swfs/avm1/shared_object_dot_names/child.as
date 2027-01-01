var names = ["save", ".save", "dir/save", "dir/../save"];
for (var i = 0; i < names.length; i++) {
    var so = SharedObject.getLocal(names[i]);
    trace("\"" + names[i] + "\" from a hidden directory: " + (so == null ? "null" : "ok"));
}
trace("Done");
