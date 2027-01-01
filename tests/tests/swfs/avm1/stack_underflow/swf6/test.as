// Every section executes one action with fewer values on the stack than the
// action takes.
//
// When the action has a result, the result is traced. Otherwise, variables that
// were created are traced, and another value is pushed and traced to show the
// state of the stack.

function f(a, b, c) {
	trace("f: " + arguments.length + ", " + a + ", " + b + ", " + c);
	return "result";
}
var o = { f: f };

function describe(value) {
	return typeof value + " " + value;
}

var known = { known: true, name: true };
for (var name in this) {
	known[name] = true;
}
function traceCreated() {
	for (var key in _root) {
		if (known[key] !== true) {
			trace("created [" + key + "]: " + describe(_root[key]));
			delete _root[key];
		}
	}
}

trace("// AsciiToChar with 0 of 1 values");
@PCode {
	AsciiToChar
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// CharToAscii with 0 of 1 values");
@PCode {
	CharToAscii
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// MBAsciiToChar with 0 of 1 values");
@PCode {
	MBAsciiToChar
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// MBCharToAscii with 0 of 1 values");
@PCode {
	MBCharToAscii
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StringLength with 0 of 1 values");
@PCode {
	StringLength
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// MBStringLength with 0 of 1 values");
@PCode {
	MBStringLength
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Increment with 0 of 1 values");
@PCode {
	Increment
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Decrement with 0 of 1 values");
@PCode {
	Decrement
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Not with 0 of 1 values");
@PCode {
	Not
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// ToInteger with 0 of 1 values");
@PCode {
	ToInteger
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// ToNumber with 0 of 1 values");
@PCode {
	ToNumber
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// ToString with 0 of 1 values");
@PCode {
	ToString
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// TypeOf with 0 of 1 values");
@PCode {
	TypeOf
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// TargetPath with 0 of 1 values");
@PCode {
	TargetPath
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Delete2 with 0 of 1 values");
@PCode {
	Delete2
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// InitArray with 0 of 1 values");
@PCode {
	InitArray
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// InitObject with 0 of 1 values");
@PCode {
	InitObject
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// PushDuplicate with 0 of 1 values");
@PCode {
	PushDuplicate
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// RandomNumber with 0 of 1 values");
@PCode {
	RandomNumber
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetVariable with 0 of 1 values");
@PCode {
	GetVariable
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Add with 0 of 2 values");
@PCode {
	Add
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Add with 1 of 2 values");
@PCode {
	Push "1"
	Add
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Add2 with 0 of 2 values");
@PCode {
	Add2
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Add2 with 1 of 2 values");
@PCode {
	Push "1"
	Add2
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Subtract with 0 of 2 values");
@PCode {
	Subtract
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Subtract with 1 of 2 values");
@PCode {
	Push "1"
	Subtract
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Multiply with 0 of 2 values");
@PCode {
	Multiply
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Multiply with 1 of 2 values");
@PCode {
	Push "1"
	Multiply
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Divide with 0 of 2 values");
@PCode {
	Divide
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Divide with 1 of 2 values");
@PCode {
	Push "1"
	Divide
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Modulo with 0 of 2 values");
@PCode {
	Modulo
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Modulo with 1 of 2 values");
@PCode {
	Push "1"
	Modulo
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// And with 0 of 2 values");
@PCode {
	And
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// And with 1 of 2 values");
@PCode {
	Push "1"
	And
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Or with 0 of 2 values");
@PCode {
	Or
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Or with 1 of 2 values");
@PCode {
	Push "1"
	Or
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// BitAnd with 0 of 2 values");
@PCode {
	BitAnd
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// BitAnd with 1 of 2 values");
@PCode {
	Push "1"
	BitAnd
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// BitOr with 0 of 2 values");
@PCode {
	BitOr
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// BitOr with 1 of 2 values");
@PCode {
	Push "1"
	BitOr
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// BitXor with 0 of 2 values");
@PCode {
	BitXor
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// BitXor with 1 of 2 values");
@PCode {
	Push "1"
	BitXor
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// BitLShift with 0 of 2 values");
@PCode {
	BitLShift
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// BitLShift with 1 of 2 values");
@PCode {
	Push "1"
	BitLShift
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// BitRShift with 0 of 2 values");
@PCode {
	BitRShift
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// BitRShift with 1 of 2 values");
@PCode {
	Push "1"
	BitRShift
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// BitURShift with 0 of 2 values");
@PCode {
	BitURShift
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// BitURShift with 1 of 2 values");
@PCode {
	Push "1"
	BitURShift
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Equals with 0 of 2 values");
@PCode {
	Equals
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Equals with 1 of 2 values");
@PCode {
	Push "1"
	Equals
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Equals2 with 0 of 2 values");
@PCode {
	Equals2
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Equals2 with 1 of 2 values");
@PCode {
	Push "1"
	Equals2
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StrictEquals with 0 of 2 values");
@PCode {
	StrictEquals
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StrictEquals with 1 of 2 values");
@PCode {
	Push "1"
	StrictEquals
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Less with 0 of 2 values");
@PCode {
	Less
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Less with 1 of 2 values");
@PCode {
	Push "1"
	Less
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Less2 with 0 of 2 values");
@PCode {
	Less2
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Less2 with 1 of 2 values");
@PCode {
	Push "1"
	Less2
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Greater with 0 of 2 values");
@PCode {
	Greater
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Greater with 1 of 2 values");
@PCode {
	Push "1"
	Greater
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StringAdd with 0 of 2 values");
@PCode {
	StringAdd
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StringAdd with 1 of 2 values");
@PCode {
	Push "1"
	StringAdd
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StringEquals with 0 of 2 values");
@PCode {
	StringEquals
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StringEquals with 1 of 2 values");
@PCode {
	Push "1"
	StringEquals
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StringLess with 0 of 2 values");
@PCode {
	StringLess
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StringLess with 1 of 2 values");
@PCode {
	Push "1"
	StringLess
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StringGreater with 0 of 2 values");
@PCode {
	StringGreater
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StringGreater with 1 of 2 values");
@PCode {
	Push "1"
	StringGreater
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// InstanceOf with 0 of 2 values");
@PCode {
	InstanceOf
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// InstanceOf with 1 of 2 values");
@PCode {
	Push "1"
	InstanceOf
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// CastOp with 0 of 2 values");
@PCode {
	CastOp
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// CastOp with 1 of 2 values");
@PCode {
	Push "1"
	CastOp
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetMember with 0 of 2 values");
@PCode {
	GetMember
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetMember with 1 of 2 values");
@PCode {
	Push "1"
	GetMember
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty with 0 of 2 values");
@PCode {
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// GetProperty with 1 of 2 values");
@PCode {
	Push "1"
	GetProperty
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Delete with 0 of 2 values");
@PCode {
	Delete
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// Delete with 1 of 2 values");
@PCode {
	Push "1"
	Delete
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// CallMethod with 0 of 2 values");
@PCode {
	CallMethod
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// CallMethod with 1 of 2 values");
@PCode {
	Push "1"
	CallMethod
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// NewMethod with 0 of 2 values");
@PCode {
	NewMethod
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// NewMethod with 1 of 2 values");
@PCode {
	Push "1"
	NewMethod
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StackSwap with 0 of 2 values");
@PCode {
	StackSwap
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StackSwap with 1 of 2 values");
@PCode {
	Push "1"
	StackSwap
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StringExtract with 0 of 3 values");
@PCode {
	StringExtract
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StringExtract with 1 of 3 values");
@PCode {
	Push "1"
	StringExtract
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// StringExtract with 2 of 3 values");
@PCode {
	Push "abc", 1
	StringExtract
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// MBStringExtract with 0 of 3 values");
@PCode {
	MBStringExtract
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// MBStringExtract with 1 of 3 values");
@PCode {
	Push "1"
	MBStringExtract
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// MBStringExtract with 2 of 3 values");
@PCode {
	Push "abc", 1
	MBStringExtract
	Push 1, "describe"
	CallFunction
	Trace
}

trace("// SetVariable with 0 of 2 values");
@PCode {
	SetVariable
	Push "next"
	Trace
}
traceCreated();

trace("// SetVariable with 1 of 2 values");
@PCode {
	Push "value"
	SetVariable
	Push "next"
	Trace
}
traceCreated();

trace("// SetMember with 0 of 3 values");
@PCode {
	SetMember
	Push "next"
	Trace
}
traceCreated();

trace("// SetMember with 1 of 3 values");
@PCode {
	Push "value"
	SetMember
	Push "next"
	Trace
}
traceCreated();

trace("// SetMember with 2 of 3 values");
@PCode {
	Push "name", "value"
	SetMember
	Push "next"
	Trace
}
traceCreated();

trace("// DefineLocal with 0 of 2 values");
@PCode {
	DefineLocal
	Push "next"
	Trace
}
traceCreated();

trace("// DefineLocal with 1 of 2 values");
@PCode {
	Push "value"
	DefineLocal
	Push "next"
	Trace
}
traceCreated();

trace("// DefineLocal2 with 0 of 1 values");
@PCode {
	DefineLocal2
	Push "next"
	Trace
}
traceCreated();

trace("// SetProperty with 0 of 3 values");
@PCode {
	SetProperty
	Push "next"
	Trace
}
traceCreated();

trace("// SetProperty with 1 of 3 values");
@PCode {
	Push "value"
	SetProperty
	Push "next"
	Trace
}
traceCreated();

trace("// SetProperty with 2 of 3 values");
@PCode {
	Push "name", "value"
	SetProperty
	Push "next"
	Trace
}
traceCreated();

trace("// Pop with 0 of 1 values");
@PCode {
	Pop
	Push "next"
	Trace
}
traceCreated();

trace("// Trace with 0 of 1 values");
@PCode {
	Trace
	Push "next"
	Trace
}
traceCreated();

trace("// StackSwap with 1 of 2 values, both results");
@PCode {
	Push "1"
	StackSwap
	Trace
	Trace
}

trace("// PushDuplicate with 0 of 1 values, both results");
@PCode {
	PushDuplicate
	Trace
	Trace
}

trace("// InitArray with 2 of 3 elements");
@PCode {
	Push "a", "b", 3
	InitArray
	Trace
}

trace("// CallFunction with 1 of 3 arguments");
@PCode {
	Push "x", 3, "f"
	CallFunction
	Trace
}

trace("// CallMethod with 1 of 3 arguments");
@PCode {
	Push "x", 3, "o"
	GetVariable
	Push "f"
	CallMethod
	Trace
}

trace("// Values after all sections");
@PCode {
	Trace
	Trace
	Trace
}
