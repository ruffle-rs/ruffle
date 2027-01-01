// Every section executes one action with a different argument count on the stack,
// and then traces the result and the value that is left on top of the stack.

function f() {
	trace("f: " + arguments.length + ", " + arguments);
	return "result";
}
function C() {
	trace("C: " + arguments.length + ", " + arguments);
}
C.prototype.toString = function() {
	return "[C]";
};
var o = { f: f, C: C };

// Returns the properties of an object created by InitObject
function describe(value) {
	if (typeof value != "object") {
		return typeof value;
	}
	var properties = [];
	for (var name in value) {
		properties.push(name + ": " + value[name]);
	}
	return "{" + properties.join(", ") + "}";
}

trace("// InitArray, 0");
@PCode {
	Push "a", "b", "c", 0
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, 1");
@PCode {
	Push "a", "b", "c", 1
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, 2");
@PCode {
	Push "a", "b", "c", 2
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, 2.9");
@PCode {
	Push "a", "b", "c", 2.9
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, -1");
@PCode {
	Push "a", "b", "c", -1
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, -0.5");
@PCode {
	Push "a", "b", "c", -0.5
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, '2'");
@PCode {
	Push "a", "b", "c", "2"
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, 'abc'");
@PCode {
	Push "a", "b", "c", "abc"
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, '0x2'");
@PCode {
	Push "a", "b", "c", "0x2"
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, ''");
@PCode {
	Push "a", "b", "c", ""
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, true");
@PCode {
	Push "a", "b", "c", true
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, false");
@PCode {
	Push "a", "b", "c", false
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, null");
@PCode {
	Push "a", "b", "c", null
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, undefined");
@PCode {
	Push "a", "b", "c", undefined
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, NaN");
@PCode {
	Push "a", "b", "c", NaN
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, Infinity");
@PCode {
	Push "a", "b", "c", Infinity
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, 2147483648");
@PCode {
	Push "a", "b", "c", 2147483648
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, 4294967297");
@PCode {
	Push "a", "b", "c", 4294967297
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitArray, -4294967295");
@PCode {
	Push "a", "b", "c", -4294967295
	InitArray
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// InitObject, 0");
@PCode {
	Push "a", "b", "c", "d", "e", 0
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, 1");
@PCode {
	Push "a", "b", "c", "d", "e", 1
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, 2");
@PCode {
	Push "a", "b", "c", "d", "e", 2
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, 2.9");
@PCode {
	Push "a", "b", "c", "d", "e", 2.9
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, -1");
@PCode {
	Push "a", "b", "c", "d", "e", -1
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, -0.5");
@PCode {
	Push "a", "b", "c", "d", "e", -0.5
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, '2'");
@PCode {
	Push "a", "b", "c", "d", "e", "2"
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, 'abc'");
@PCode {
	Push "a", "b", "c", "d", "e", "abc"
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, '0x2'");
@PCode {
	Push "a", "b", "c", "d", "e", "0x2"
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, ''");
@PCode {
	Push "a", "b", "c", "d", "e", ""
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, true");
@PCode {
	Push "a", "b", "c", "d", "e", true
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, false");
@PCode {
	Push "a", "b", "c", "d", "e", false
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, null");
@PCode {
	Push "a", "b", "c", "d", "e", null
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, undefined");
@PCode {
	Push "a", "b", "c", "d", "e", undefined
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, NaN");
@PCode {
	Push "a", "b", "c", "d", "e", NaN
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, Infinity");
@PCode {
	Push "a", "b", "c", "d", "e", Infinity
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, 2147483648");
@PCode {
	Push "a", "b", "c", "d", "e", 2147483648
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, 4294967297");
@PCode {
	Push "a", "b", "c", "d", "e", 4294967297
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// InitObject, -4294967295");
@PCode {
	Push "a", "b", "c", "d", "e", -4294967295
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
	Pop
	Pop
}

trace("// CallFunction, 0");
@PCode {
	Push "a", "b", "c", 0
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, 1");
@PCode {
	Push "a", "b", "c", 1
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, 2");
@PCode {
	Push "a", "b", "c", 2
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, 2.9");
@PCode {
	Push "a", "b", "c", 2.9
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, -1");
@PCode {
	Push "a", "b", "c", -1
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, -0.5");
@PCode {
	Push "a", "b", "c", -0.5
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, '2'");
@PCode {
	Push "a", "b", "c", "2"
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, 'abc'");
@PCode {
	Push "a", "b", "c", "abc"
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, '0x2'");
@PCode {
	Push "a", "b", "c", "0x2"
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, ''");
@PCode {
	Push "a", "b", "c", ""
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, true");
@PCode {
	Push "a", "b", "c", true
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, false");
@PCode {
	Push "a", "b", "c", false
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, null");
@PCode {
	Push "a", "b", "c", null
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, undefined");
@PCode {
	Push "a", "b", "c", undefined
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, NaN");
@PCode {
	Push "a", "b", "c", NaN
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, Infinity");
@PCode {
	Push "a", "b", "c", Infinity
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, 2147483648");
@PCode {
	Push "a", "b", "c", 2147483648
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, 4294967297");
@PCode {
	Push "a", "b", "c", 4294967297
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallFunction, -4294967295");
@PCode {
	Push "a", "b", "c", -4294967295
	Push "f"
	CallFunction
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, 0");
@PCode {
	Push "a", "b", "c", 0
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, 1");
@PCode {
	Push "a", "b", "c", 1
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, 2");
@PCode {
	Push "a", "b", "c", 2
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, 2.9");
@PCode {
	Push "a", "b", "c", 2.9
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, -1");
@PCode {
	Push "a", "b", "c", -1
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, -0.5");
@PCode {
	Push "a", "b", "c", -0.5
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, '2'");
@PCode {
	Push "a", "b", "c", "2"
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, 'abc'");
@PCode {
	Push "a", "b", "c", "abc"
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, '0x2'");
@PCode {
	Push "a", "b", "c", "0x2"
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, ''");
@PCode {
	Push "a", "b", "c", ""
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, true");
@PCode {
	Push "a", "b", "c", true
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, false");
@PCode {
	Push "a", "b", "c", false
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, null");
@PCode {
	Push "a", "b", "c", null
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, undefined");
@PCode {
	Push "a", "b", "c", undefined
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, NaN");
@PCode {
	Push "a", "b", "c", NaN
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, Infinity");
@PCode {
	Push "a", "b", "c", Infinity
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, 2147483648");
@PCode {
	Push "a", "b", "c", 2147483648
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, 4294967297");
@PCode {
	Push "a", "b", "c", 4294967297
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewObject, -4294967295");
@PCode {
	Push "a", "b", "c", -4294967295
	Push "C"
	NewObject
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, 0");
@PCode {
	Push "a", "b", "c", 0
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, 1");
@PCode {
	Push "a", "b", "c", 1
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, 2");
@PCode {
	Push "a", "b", "c", 2
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, 2.9");
@PCode {
	Push "a", "b", "c", 2.9
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, -1");
@PCode {
	Push "a", "b", "c", -1
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, -0.5");
@PCode {
	Push "a", "b", "c", -0.5
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, '2'");
@PCode {
	Push "a", "b", "c", "2"
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, 'abc'");
@PCode {
	Push "a", "b", "c", "abc"
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, '0x2'");
@PCode {
	Push "a", "b", "c", "0x2"
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, ''");
@PCode {
	Push "a", "b", "c", ""
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, true");
@PCode {
	Push "a", "b", "c", true
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, false");
@PCode {
	Push "a", "b", "c", false
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, null");
@PCode {
	Push "a", "b", "c", null
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, undefined");
@PCode {
	Push "a", "b", "c", undefined
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, NaN");
@PCode {
	Push "a", "b", "c", NaN
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, Infinity");
@PCode {
	Push "a", "b", "c", Infinity
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, 2147483648");
@PCode {
	Push "a", "b", "c", 2147483648
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, 4294967297");
@PCode {
	Push "a", "b", "c", 4294967297
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// CallMethod, -4294967295");
@PCode {
	Push "a", "b", "c", -4294967295
	Push "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, 0");
@PCode {
	Push "a", "b", "c", 0
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, 1");
@PCode {
	Push "a", "b", "c", 1
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, 2");
@PCode {
	Push "a", "b", "c", 2
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, 2.9");
@PCode {
	Push "a", "b", "c", 2.9
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, -1");
@PCode {
	Push "a", "b", "c", -1
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, -0.5");
@PCode {
	Push "a", "b", "c", -0.5
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, '2'");
@PCode {
	Push "a", "b", "c", "2"
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, 'abc'");
@PCode {
	Push "a", "b", "c", "abc"
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, '0x2'");
@PCode {
	Push "a", "b", "c", "0x2"
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, ''");
@PCode {
	Push "a", "b", "c", ""
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, true");
@PCode {
	Push "a", "b", "c", true
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, false");
@PCode {
	Push "a", "b", "c", false
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, null");
@PCode {
	Push "a", "b", "c", null
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, undefined");
@PCode {
	Push "a", "b", "c", undefined
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, NaN");
@PCode {
	Push "a", "b", "c", NaN
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, Infinity");
@PCode {
	Push "a", "b", "c", Infinity
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, 2147483648");
@PCode {
	Push "a", "b", "c", 2147483648
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, 4294967297");
@PCode {
	Push "a", "b", "c", 4294967297
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}

trace("// NewMethod, -4294967295");
@PCode {
	Push "a", "b", "c", -4294967295
	Push "o"
	GetVariable
	Push "C"
	NewMethod
	Trace
	Trace
	Pop
	Pop
	Pop
}
