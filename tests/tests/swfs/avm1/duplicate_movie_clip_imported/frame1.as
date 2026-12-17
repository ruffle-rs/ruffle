duplicateMovieClip("original", "copy", 2);
trace("copy: " + copy);
original.duplicateMovieClip("copy2", 3);
trace("copy2: " + copy2);
duplicateMovieClip("sharedId", "copy3", 4);
trace("copy3: " + copy3);
