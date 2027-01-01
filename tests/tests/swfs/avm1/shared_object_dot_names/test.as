var names = [
    "save", ".save", "..save", "...", "/.save",
    "dir/.save", "dir/..save", "x/y/.save",
    ".dir/save", "dir/.dir/save", "dir/..dir/save", "dir/.../save",
    "dir/../save", "dir/x/../save"
];
for (var i = 0; i < names.length; i++) {
    var so = SharedObject.getLocal(names[i]);
    trace("\"" + names[i] + "\": " + (so == null ? "null" : "ok"));
}

_root.createEmptyMovieClip("child", 1).loadMovie(".hidden/child.swf");
