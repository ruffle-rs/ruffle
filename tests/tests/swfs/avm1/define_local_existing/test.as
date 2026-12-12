// Loads v8.swf and then v6.swf into _level1. Both run common.as, in
// SWF 8 and in SWF 6, where names are case-insensitive (so `var sound;`
// can refer to `_global.Sound`).

var loaded = 0;
var movies = ["v8.swf", "v6.swf"];

function next() {
    if (loaded < movies.length) {
        loadMovieNum(movies[loaded], 1);
        loaded++;
        return;
    }

    trace("Done");
}

next();
