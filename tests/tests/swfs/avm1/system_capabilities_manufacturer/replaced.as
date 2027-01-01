// Gets replaced by a SWF of a different version without reading the vendor.

trace("// root, SWF " + this.getSWFVersion());
loadMovieNum(this.getSWFVersion() == 8 ? "loaded.swf9.swf" : "loaded.swf8.swf", 0);
