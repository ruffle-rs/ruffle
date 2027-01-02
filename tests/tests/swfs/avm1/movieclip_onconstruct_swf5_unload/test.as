var host = this;
var constructCalls = 0;

MovieClip.prototype.onConstruct = function() {
    constructCalls++;
    trace("onConstruct called for " + this._name);
};

trace("unload target exists: " + (host.unloadTarget != undefined));
host.unloadTarget.unloadMovie();
