// Runs on the timeline of the clip _root.caller. Uses functions from test.as.
trace("// paths used by code in another clip");
for (var i = 0; i < _root.paths.length; i++) {
    var path = _root.paths[i];
    var clip = _root.prepare().a;
    _root.report("\"" + path + "\" method", clip.swapDepths(path));
    clip = _root.prepare().a;
    _root.report("\"" + path + "\" call", clip.swapDepths.call(clip, path));
    clip = _root.prepare().a;
    _root.report("\"" + path + "\" apply", clip.swapDepths.apply(clip, [path]));
}
