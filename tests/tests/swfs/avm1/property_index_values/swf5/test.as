// Every section uses a different property index with the actions GetProperty and
// SetProperty. Indices 20 and 21 are the position of the mouse, so only the type of
// their values is traced.

_root._x = 12;
_root._y = 34;

function traceProperties() {
	trace(_root._x + ", " + _root._y + ", " + _root._xscale + ", " + _root._alpha + ", " + _root._visible);
	_root._x = 12;
	_root._y = 34;
	_root._xscale = 100;
	_root._alpha = 100;
}

function describe(value) {
	return typeof value + " " + value;
}

trace("// GetProperty, 0");
@PCode {
	Push "_root", 0
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, 1");
@PCode {
	Push "_root", 1
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, 2.9");
@PCode {
	Push "_root", 2.9
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, -1");
@PCode {
	Push "_root", -1
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, -0.5");
@PCode {
	Push "_root", -0.5
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, '6'");
@PCode {
	Push "_root", "6"
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, '_x'");
@PCode {
	Push "_root", "_x"
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, 'abc'");
@PCode {
	Push "_root", "abc"
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, '0x6'");
@PCode {
	Push "_root", "0x6"
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, ' 6'");
@PCode {
	Push "_root", " 6"
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, ''");
@PCode {
	Push "_root", ""
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, true");
@PCode {
	Push "_root", true
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, false");
@PCode {
	Push "_root", false
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, null");
@PCode {
	Push "_root", null
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, undefined");
@PCode {
	Push "_root", undefined
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, NaN");
@PCode {
	Push "_root", NaN
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, Infinity");
@PCode {
	Push "_root", Infinity
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, 20");
@PCode {
	Push "_root", 20
	GetProperty
	TypeOf
	Trace
}

trace("// GetProperty, 21");
@PCode {
	Push "_root", 21
	GetProperty
	TypeOf
	Trace
}

trace("// GetProperty, 22");
@PCode {
	Push "_root", 22
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, 23");
@PCode {
	Push "_root", 23
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, 100");
@PCode {
	Push "_root", 100
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, 65536");
@PCode {
	Push "_root", 65536
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty, 4294967296");
@PCode {
	Push "_root", 4294967296
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// SetProperty, 0");
@PCode {
	Push "_root", 0, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, 1");
@PCode {
	Push "_root", 1, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, 2.9");
@PCode {
	Push "_root", 2.9, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, -1");
@PCode {
	Push "_root", -1, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, -0.5");
@PCode {
	Push "_root", -0.5, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, '6'");
@PCode {
	Push "_root", "6", 50
	SetProperty
}
traceProperties();

trace("// SetProperty, '_x'");
@PCode {
	Push "_root", "_x", 50
	SetProperty
}
traceProperties();

trace("// SetProperty, 'abc'");
@PCode {
	Push "_root", "abc", 50
	SetProperty
}
traceProperties();

trace("// SetProperty, '0x6'");
@PCode {
	Push "_root", "0x6", 50
	SetProperty
}
traceProperties();

trace("// SetProperty, ' 6'");
@PCode {
	Push "_root", " 6", 50
	SetProperty
}
traceProperties();

trace("// SetProperty, ''");
@PCode {
	Push "_root", "", 50
	SetProperty
}
traceProperties();

trace("// SetProperty, true");
@PCode {
	Push "_root", true, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, false");
@PCode {
	Push "_root", false, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, null");
@PCode {
	Push "_root", null, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, undefined");
@PCode {
	Push "_root", undefined, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, NaN");
@PCode {
	Push "_root", NaN, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, Infinity");
@PCode {
	Push "_root", Infinity, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, 20");
@PCode {
	Push "_root", 20, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, 21");
@PCode {
	Push "_root", 21, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, 22");
@PCode {
	Push "_root", 22, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, 23");
@PCode {
	Push "_root", 23, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, 100");
@PCode {
	Push "_root", 100, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, 65536");
@PCode {
	Push "_root", 65536, 50
	SetProperty
}
traceProperties();

trace("// SetProperty, 4294967296");
@PCode {
	Push "_root", 4294967296, 50
	SetProperty
}
traceProperties();
