MovieClip.prototype.onConstruct = function() {
    trace("onConstruct: " + this._name);
    if (this._name == "unloadTarget") {
        trace(
            "onConstruct unload properties: " +
            this.customProperty + "," +
            this._lockroot + "," +
            (this.onRelease != undefined)
        );
    }
};
