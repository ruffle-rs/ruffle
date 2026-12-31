createEmptyMovieClip("createdUntouched", 5);
createEmptyMovieClip("createdLoaded", 6);
createEmptyMovieClip("createdFailed", 7);
createEmptyMovieClip("createdUnloaded", 8);

placedLoaded.loadMovie("loaded.swf");
placedFailed.loadMovie("missing.swf");
placedUnloaded.loadMovie("loaded.swf");
createdLoaded.loadMovie("loaded.swf");
createdFailed.loadMovie("missing.swf");
createdUnloaded.loadMovie("loaded.swf");
loadMovieNum("loaded.swf", 1);

var nextDepth = 100;

function attach(clip) {
    return clip.attachMovie("exported", "attached", 1);
}

function duplicate(clip) {
    trace(clip + ", frames: " + clip._totalframes + ", child: " + clip.child);

    var copyName = clip._name + "Copy";
    trace("  method: " + clip.duplicateMovieClip(copyName, nextDepth++));

    var copyName2 = clip._name + "Copy2";
    duplicateMovieClip(clip, copyName2, nextDepth++);
    trace("  function: " + clip._parent[copyName2]);

    trace("  attached to the original: " + attach(clip));
    trace("  attached to the copy: " + attach(clip._parent[copyName]));
}

var frame = 0;
onEnterFrame = function() {
    frame++;

    if (frame == 8) {
        placedUnloaded.unloadMovie();
        createdUnloaded.unloadMovie();
    } else if (frame == 12) {
        duplicate(placedUntouched);
        duplicate(placedLoaded);
        duplicate(placedFailed);
        duplicate(placedUnloaded);

        duplicate(createdUntouched);
        duplicate(createdLoaded);
        duplicate(createdFailed);
        duplicate(createdUnloaded);

        duplicate(_level1);
        duplicate(placedLoaded.child);

        trace("// Done");
        onEnterFrame = null;
    }
};

stop();
