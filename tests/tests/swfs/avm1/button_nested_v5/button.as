trace("inner button clicked");
trace("this: " + this);
trace("_parent: " + _parent);
function traceProps() {
    trace("traceProps():")
    trace("  this: " + this);
    trace("  _x: " + _x);
    trace("  _y: " + _y);
    trace("  _xscale: " + _xscale);
    trace("  _yscale: " + _yscale);
    trace("  _currentframe: " + _currentframe);
    trace("  _totalframes: " + _totalframes);
    trace("  _target: " + _target);
    trace("  _framesloaded: " + _framesloaded);
    trace("  _name: " + _name);
    trace("  _parent: " + _parent);
    trace("  typeof _parent: " + typeof _parent);
    trace("  _highquality: " + _highquality);
    trace("  _quality: " + _quality);
    trace("  _url: " + unescape(_url).split("/").pop());
    trace("  foo: " + foo);
}
traceProps();
