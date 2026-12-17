stop();

MovieClip.prototype.onConstruct = function() {
    trace("onConstruct: " + this._name);
};

var created = createEmptyMovieClip("created", 1);
trace("createEmptyMovieClip returned: " + (created != undefined));

var duplicated = created.duplicateMovieClip("duplicated", 2);
trace("duplicateMovieClip returned: " + (duplicated != undefined));

var attached = attachMovie("rootSymbol", "attached", 3);
trace("attachMovie returned: " + (attached != undefined));
