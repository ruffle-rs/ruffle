trace("AVM1 Loader child root first frame");
this.onUnload = function() {
    trace("AVM1 Loader child root onUnload");
};
trace("AVM1 Loader child root before unload: frames=" + this._totalframes);
this.unloadMovie();
trace("AVM1 Loader child root unloadMovie returned");
