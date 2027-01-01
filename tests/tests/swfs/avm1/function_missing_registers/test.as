// Reads and writes registers 0 to 4 in functions with various numbers of local
// registers, including registers that a function doesn't have. There are only
// four global registers, 0 to 3.

function traceRegisters(label, r0, r1, r2, r3, r4) {
    trace("  " + label + ": " + r0 + ", " + r1 + ", " + r2 + ", " + r3 + ", " + r4);
}

@PCode {
    DefineFunction2 "noRegisters", 0, 0, false, false, true, false, true, false, true, false, false {
        Push register4, register3, register2, register1, register0, "before writing", 6, "traceRegisters"
        CallFunction
        Pop
        Push "local0"
        StoreRegister 0
        Pop
        Push "local1"
        StoreRegister 1
        Pop
        Push "local2"
        StoreRegister 2
        Pop
        Push "local3"
        StoreRegister 3
        Pop
        Push "local4"
        StoreRegister 4
        Pop
        Push register4, register3, register2, register1, register0, "after writing", 6, "traceRegisters"
        CallFunction
        Pop
    }
}

@PCode {
    DefineFunction2 "oneRegister", 0, 1, false, false, true, false, true, false, true, false, false {
        Push register4, register3, register2, register1, register0, "before writing", 6, "traceRegisters"
        CallFunction
        Pop
        Push "local0"
        StoreRegister 0
        Pop
        Push "local1"
        StoreRegister 1
        Pop
        Push "local2"
        StoreRegister 2
        Pop
        Push "local3"
        StoreRegister 3
        Pop
        Push "local4"
        StoreRegister 4
        Pop
        Push register4, register3, register2, register1, register0, "after writing", 6, "traceRegisters"
        CallFunction
        Pop
    }
}

@PCode {
    DefineFunction2 "twoRegisters", 0, 2, false, false, true, false, true, false, true, false, false {
        Push register4, register3, register2, register1, register0, "before writing", 6, "traceRegisters"
        CallFunction
        Pop
        Push "local0"
        StoreRegister 0
        Pop
        Push "local1"
        StoreRegister 1
        Pop
        Push "local2"
        StoreRegister 2
        Pop
        Push "local3"
        StoreRegister 3
        Pop
        Push "local4"
        StoreRegister 4
        Pop
        Push register4, register3, register2, register1, register0, "after writing", 6, "traceRegisters"
        CallFunction
        Pop
    }
}

@PCode {
    DefineFunction2 "fiveRegisters", 0, 5, false, false, true, false, true, false, true, false, false {
        Push register4, register3, register2, register1, register0, "before writing", 6, "traceRegisters"
        CallFunction
        Pop
        Push "local0"
        StoreRegister 0
        Pop
        Push "local1"
        StoreRegister 1
        Pop
        Push "local2"
        StoreRegister 2
        Pop
        Push "local3"
        StoreRegister 3
        Pop
        Push "local4"
        StoreRegister 4
        Pop
        Push register4, register3, register2, register1, register0, "after writing", 6, "traceRegisters"
        CallFunction
        Pop
    }
}

@PCode {
    DefineFunction2 "parameterInMissingRegister", 1, 1, false, false, true, false, true, false, true, false, false, 2, "parameter" {
        Push register4, register3, register2, register1, register0, "before writing", 6, "traceRegisters"
        CallFunction
        Pop
        Push "local0"
        StoreRegister 0
        Pop
        Push "local1"
        StoreRegister 1
        Pop
        Push "local2"
        StoreRegister 2
        Pop
        Push "local3"
        StoreRegister 3
        Pop
        Push "local4"
        StoreRegister 4
        Pop
        Push register4, register3, register2, register1, register0, "after writing", 6, "traceRegisters"
        CallFunction
        Pop
    }
}

@PCode {
    DefineFunction2 "thisInMissingRegister", 0, 1, false, false, true, false, true, false, false, true, false {
        Push register4, register3, register2, register1, register0, "before writing", 6, "traceRegisters"
        CallFunction
        Pop
        Push "local0"
        StoreRegister 0
        Pop
        Push "local1"
        StoreRegister 1
        Pop
        Push "local2"
        StoreRegister 2
        Pop
        Push "local3"
        StoreRegister 3
        Pop
        Push "local4"
        StoreRegister 4
        Pop
        Push register4, register3, register2, register1, register0, "after writing", 6, "traceRegisters"
        CallFunction
        Pop
    }
}

@PCode {
    DefineFunction "oldFunction", 0 {
        Push register4, register3, register2, register1, register0, "before writing", 6, "traceRegisters"
        CallFunction
        Pop
        Push "local0"
        StoreRegister 0
        Pop
        Push "local1"
        StoreRegister 1
        Pop
        Push "local2"
        StoreRegister 2
        Pop
        Push "local3"
        StoreRegister 3
        Pop
        Push "local4"
        StoreRegister 4
        Pop
        Push register4, register3, register2, register1, register0, "after writing", 6, "traceRegisters"
        CallFunction
        Pop
    }
}

// Calls a function with fewer local registers between writing and reading its own.
@PCode {
    DefineFunction2 "callingOther", 0, 3, false, false, true, false, true, false, true, false, false {
        Push "outer0"
        StoreRegister 0
        Pop
        Push "outer1"
        StoreRegister 1
        Pop
        Push "outer2"
        StoreRegister 2
        Pop
        Push "outer3"
        StoreRegister 3
        Pop
        Push "outer4"
        StoreRegister 4
        Pop
        Push 0, "oneRegister"
        CallFunction
        Pop
        Push register4, register3, register2, register1, register0, "after calling oneRegister", 6, "traceRegisters"
        CallFunction
        Pop
    }
}

trace("// a function without local registers");
@PCode {
    Push "global0"
    StoreRegister 0
    Pop
    Push "global1"
    StoreRegister 1
    Pop
    Push "global2"
    StoreRegister 2
    Pop
    Push "global3"
    StoreRegister 3
    Pop
    Push "global4"
    StoreRegister 4
    Pop
    Push 0, "noRegisters"
    CallFunction
    Pop
    Push register4, register3, register2, register1, register0, "global after the call", 6, "traceRegisters"
    CallFunction
    Pop
}

trace("// a function with one local register");
@PCode {
    Push "global0"
    StoreRegister 0
    Pop
    Push "global1"
    StoreRegister 1
    Pop
    Push "global2"
    StoreRegister 2
    Pop
    Push "global3"
    StoreRegister 3
    Pop
    Push "global4"
    StoreRegister 4
    Pop
    Push 0, "oneRegister"
    CallFunction
    Pop
    Push register4, register3, register2, register1, register0, "global after the call", 6, "traceRegisters"
    CallFunction
    Pop
}

trace("// a function with two local registers");
@PCode {
    Push "global0"
    StoreRegister 0
    Pop
    Push "global1"
    StoreRegister 1
    Pop
    Push "global2"
    StoreRegister 2
    Pop
    Push "global3"
    StoreRegister 3
    Pop
    Push "global4"
    StoreRegister 4
    Pop
    Push 0, "twoRegisters"
    CallFunction
    Pop
    Push register4, register3, register2, register1, register0, "global after the call", 6, "traceRegisters"
    CallFunction
    Pop
}

trace("// a function with five local registers");
@PCode {
    Push "global0"
    StoreRegister 0
    Pop
    Push "global1"
    StoreRegister 1
    Pop
    Push "global2"
    StoreRegister 2
    Pop
    Push "global3"
    StoreRegister 3
    Pop
    Push "global4"
    StoreRegister 4
    Pop
    Push 0, "fiveRegisters"
    CallFunction
    Pop
    Push register4, register3, register2, register1, register0, "global after the call", 6, "traceRegisters"
    CallFunction
    Pop
}

trace("// a parameter in a register past the local ones");
@PCode {
    Push "global0"
    StoreRegister 0
    Pop
    Push "global1"
    StoreRegister 1
    Pop
    Push "global2"
    StoreRegister 2
    Pop
    Push "global3"
    StoreRegister 3
    Pop
    Push "global4"
    StoreRegister 4
    Pop
    Push "argument", 1, "parameterInMissingRegister"
    CallFunction
    Pop
    Push register4, register3, register2, register1, register0, "global after the call", 6, "traceRegisters"
    CallFunction
    Pop
}

trace("// `this` in a register past the local ones");
@PCode {
    Push "global0"
    StoreRegister 0
    Pop
    Push "global1"
    StoreRegister 1
    Pop
    Push "global2"
    StoreRegister 2
    Pop
    Push "global3"
    StoreRegister 3
    Pop
    Push "global4"
    StoreRegister 4
    Pop
    Push 0, "thisInMissingRegister"
    CallFunction
    Pop
    Push register4, register3, register2, register1, register0, "global after the call", 6, "traceRegisters"
    CallFunction
    Pop
}

trace("// a function defined by DefineFunction");
@PCode {
    Push "global0"
    StoreRegister 0
    Pop
    Push "global1"
    StoreRegister 1
    Pop
    Push "global2"
    StoreRegister 2
    Pop
    Push "global3"
    StoreRegister 3
    Pop
    Push "global4"
    StoreRegister 4
    Pop
    Push 0, "oldFunction"
    CallFunction
    Pop
    Push register4, register3, register2, register1, register0, "global after the call", 6, "traceRegisters"
    CallFunction
    Pop
}

trace("// a function calling a function with one local register");
@PCode {
    Push "global0"
    StoreRegister 0
    Pop
    Push "global1"
    StoreRegister 1
    Pop
    Push "global2"
    StoreRegister 2
    Pop
    Push "global3"
    StoreRegister 3
    Pop
    Push "global4"
    StoreRegister 4
    Pop
    Push 0, "callingOther"
    CallFunction
    Pop
    Push register4, register3, register2, register1, register0, "global after the call", 6, "traceRegisters"
    CallFunction
    Pop
}
