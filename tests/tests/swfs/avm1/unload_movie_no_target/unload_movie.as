marker = "unload_movie.swf";
createEmptyMovieClip("inner", 1);

tellTarget("/nope") {
    unloadMovie("");
}
