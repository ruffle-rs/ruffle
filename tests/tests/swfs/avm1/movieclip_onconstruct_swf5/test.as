stop();

var constructCalls = 0;

MovieClip.prototype.onConstruct = function() {
    constructCalls++;
    trace("onConstruct called for " + this._name);
};

duplicateMovieClip("source", "duplicated", 2);

var duplicated = this.duplicated;
trace("duplicate exists: " + (duplicated != undefined));
trace("SWF5 onConstruct calls: " + constructCalls);

if (duplicated != undefined && constructCalls == 0) {
    trace("SWF5_ONCONSTRUCT_COMPLETE");
} else {
    trace("SWF5_ONCONSTRUCT_UNEXPECTED");
}
