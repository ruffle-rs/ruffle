// Each case SWF runs in its own level and calls unloadMovie, loadMovie or
// loadVariables with an empty target path inside a tellTarget that leaves
// no current target: a path that doesn't exist, or undefined in SWF 8.
// On the fourth frame, this movie traces what each level contains.
loadMovieNum("unload_movie.swf", 1);
loadMovieNum("load_movie.swf", 2);
loadMovieNum("load_variables.swf", 3);
loadMovieNum("undefined_target.swf", 4);

var ticks = 0;
onEnterFrame = function() {
    ticks++;

    if (ticks < 4) {
        return;
    }

    trace("_level1: " + _level1.marker + ", inner " + typeof(_level1.inner));
    trace("_level2: " + _level2.marker);
    trace("_level3: " + _level3.marker + ", loaded " + _level3.loaded + ", control " + _level3.control.loaded);
    trace("_level4: " + _level4.marker);
    delete onEnterFrame;
};
