marker = "load_variables.swf";

// Control: the same variables loaded into an existing clip.
createEmptyMovieClip("control", 1);
loadVariables("vars.txt", control);

tellTarget("/nope") {
    loadVariables("vars.txt", "");
}
