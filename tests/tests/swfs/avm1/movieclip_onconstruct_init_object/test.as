stop();

var constructsBeforeInit = 0;

MovieClip.prototype.onConstruct = function() {
    trace("onConstruct " + this._name + " before init value=" + this.initValue);
    if (this.initValue == undefined) {
        constructsBeforeInit++;
    }
    this.initValue = "construct default";
};

var attached = attachMovie("testSymbol", "attached", 1, {initValue: "attach init"});
trace("attachMovie final value: " + attached.initValue);

var duplicated = attached.duplicateMovieClip(
    "duplicated",
    2,
    {initValue: "duplicate init"}
);
trace("duplicateMovieClip final value: " + duplicated.initValue);

if (constructsBeforeInit == 2
    && attached.initValue == "attach init"
    && duplicated.initValue == "duplicate init") {
    trace("INIT_OBJECT_ORDER_COMPLETE");
} else {
    trace("INIT_OBJECT_ORDER_UNEXPECTED");
}
