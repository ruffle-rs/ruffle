package {
    import flash.utils.ByteArray;
    import flash.utils.Endian;

    // Assembles a SWF with a single lazy DoABC tag.
    //
    // Methods are objects with the properties:
    //   code, params, returns, flags, optional, stack, locals, initScope, maxScope,
    //   exceptions and traits.
    //
    // Code is a string of tokens separated by spaces:
    //   name      opcode
    //   5         u30
    //   @ns::name index of a multiname
    //   'text'    index of a string
    //   #5        index of an int
    //   %1.5      index of a double
    //   +5, -5    s24
    //   L:        label
    //   >L        s24, relative to the byte after it
    public class AbcAssembler {
        private static const OPCODES:Object = {
            add: 0xa0, addi: 0xc5, applytype: 0x53, astype: 0x86, astypelate: 0x87,
            bitand: 0xa8, bitnot: 0x97, bitor: 0xa9, bitxor: 0xaa, bkpt: 0x01, bkptline: 0xf2,
            call: 0x41, callmethod: 0x43, callproperty: 0x46, callproplex: 0x4c,
            callpropvoid: 0x4f, callstatic: 0x44, callsuper: 0x45, callsupervoid: 0x4e,
            checkfilter: 0x78, coerce: 0x80, coercea: 0x82, coerceb: 0x81, coerced: 0x84,
            coercei: 0x83, coerceo: 0x89, coerces: 0x85, coerceu: 0x88, construct: 0x42,
            constructprop: 0x4a, constructsuper: 0x49, convertb: 0x76, convertd: 0x75,
            converti: 0x73, converto: 0x77, converts: 0x70, convertu: 0x74, debug: 0xef,
            debugfile: 0xf1, debugline: 0xf0, declocal: 0x94, declocali: 0xc3, decrement: 0x93,
            decrementi: 0xc1, deleteproperty: 0x6a, divide: 0xa3, dup: 0x2a, dxns: 0x06,
            dxnslate: 0x07, equals: 0xab, escxattr: 0x72, escxelem: 0x71, finddef: 0x5f,
            findproperty: 0x5e, findpropstrict: 0x5d, getdescendants: 0x59,
            getglobalscope: 0x64, getglobalslot: 0x6e, getlex: 0x60, getlocal: 0x62,
            getlocal0: 0xd0, getlocal1: 0xd1, getlocal2: 0xd2, getlocal3: 0xd3,
            getouterscope: 0x67, getproperty: 0x66, getscopeobject: 0x65, getslot: 0x6c,
            getsuper: 0x04, greaterequals: 0xb0, greaterthan: 0xaf, hasnext: 0x1f,
            hasnext2: 0x32, ifeq: 0x13, iffalse: 0x12, ifge: 0x18, ifgt: 0x17, ifle: 0x16,
            iflt: 0x15, ifne: 0x14, ifnge: 0x0f, ifngt: 0x0e, ifnle: 0x0d, ifnlt: 0x0c,
            ifstricteq: 0x19, ifstrictne: 0x1a, iftrue: 0x11, "in": 0xb4, inclocal: 0x92,
            inclocali: 0xc2, increment: 0x91, incrementi: 0xc0, initproperty: 0x68,
            "instanceof": 0xb1, istype: 0xb2, istypelate: 0xb3, jump: 0x10, kill: 0x08,
            label: 0x09, lessequals: 0xae, lessthan: 0xad, lf32: 0x38, lf64: 0x39, li16: 0x36,
            li32: 0x37, li8: 0x35, lookupswitch: 0x1b, lshift: 0xa5, modulo: 0xa4,
            multiply: 0xa2, multiplyi: 0xc7, negate: 0x90, negatei: 0xc4, newactivation: 0x57,
            newarray: 0x56, newcatch: 0x5a, newclass: 0x58, newfunction: 0x40, newobject: 0x55,
            nextname: 0x1e, nextvalue: 0x23, nop: 0x02, not: 0x96, pop: 0x29, popscope: 0x1d,
            pushbyte: 0x24, pushdouble: 0x2f, pushfalse: 0x27, pushint: 0x2d,
            pushnamespace: 0x31, pushnan: 0x28, pushnull: 0x20, pushscope: 0x30,
            pushshort: 0x25, pushstring: 0x2c, pushtrue: 0x26, pushuint: 0x2e,
            pushundefined: 0x21, pushwith: 0x1c, returnvalue: 0x48, returnvoid: 0x47,
            rshift: 0xa6, setglobalslot: 0x6f, setlocal: 0x63, setlocal0: 0xd4, setlocal1: 0xd5,
            setlocal2: 0xd6, setlocal3: 0xd7, setproperty: 0x61, setslot: 0x6d, setsuper: 0x05,
            sf32: 0x3d, sf64: 0x3e, si16: 0x3b, si32: 0x3c, si8: 0x3a, strictequals: 0xac,
            subtract: 0xa1, subtracti: 0xc6, swap: 0x2b, sxi1: 0x50, sxi16: 0x52, sxi8: 0x51,
            "throw": 0x03, timestamp: 0xf3, "typeof": 0x95, urshift: 0xa7
        };

        private static const TRAIT_KINDS:Object = {
            slot: 0, method: 1, getter: 2, setter: 3, "class": 4, "function": 5, "const": 6
        };

        private var ints:Array = [];
        private var doubles:Array = [];
        private var strings:Array = [];
        private var namespaces:Array = [];
        private var multinames:Array = [];
        private var methods:Array = [];
        private var bodies:Array = [];
        private var classes:Array = [];
        private var scripts:Array = [];

        public function addScript(init:Object, traits:Array):void {
            scripts.push({init: addMethod(init), traits: writeTraits(traits)});
        }

        // Adds a class with the properties:
        //   name, base, flags, interfaces, init, cinit, traits, staticTraits
        public function addClass(cls:Object):uint {
            var defaultInit:Object = {code: "returnvoid"};
            var instance:ByteArray = newBytes();
            u30(instance, multiname(cls.name));
            u30(instance, cls.base == null ? 0 : multiname(cls.base));
            instance.writeByte(cls.flags || 0);
            var interfaces:Array = cls.interfaces || [];
            u30(instance, interfaces.length);
            for each (var name:String in interfaces) {
                u30(instance, multiname(name));
            }
            u30(instance, addMethod(cls.init || defaultInit));
            instance.writeBytes(writeTraits(cls.traits || []));

            var statics:ByteArray = newBytes();
            u30(statics, addMethod(cls.cinit || defaultInit));
            statics.writeBytes(writeTraits(cls.staticTraits || []));
            classes.push({instance: instance, statics: statics});
            return classes.length - 1;
        }

        public function addMethod(method:Object):uint {
            var info:ByteArray = newBytes();
            var params:Array = method.params || [];
            u30(info, params.length);
            u30(info, type(method.returns));
            for each (var param:String in params) {
                u30(info, type(param));
            }
            u30(info, 0);
            info.writeByte((method.flags || 0) | (method.optional ? 0x08 : 0));
            if (method.optional) {
                u30(info, method.optional.length);
                for each (var value:Array in method.optional) {
                    u30(info, value[0]);
                    info.writeByte(value[1]);
                }
            }
            var index:uint = methods.push(info) - 1;
            if (method.code == null) {
                return index;
            }

            var code:ByteArray = assemble(method.code);
            var body:ByteArray = newBytes();
            u30(body, index);
            u30(body, or(method.stack, 10));
            u30(body, or(method.locals, params.length + 1));
            u30(body, or(method.initScope, 0));
            u30(body, or(method.maxScope, 10));
            u30(body, code.length);
            body.writeBytes(code);
            var exceptions:Array = method.exceptions || [];
            u30(body, exceptions.length);
            for each (var exception:Array in exceptions) {
                u30(body, exception[0]);
                u30(body, exception[1]);
                u30(body, exception[2]);
                u30(body, type(exception[3]));
                u30(body, exception[4] == null ? 0 : multiname(exception[4]));
            }
            body.writeBytes(writeTraits(method.traits || []));
            bodies.push(body);
            return index;
        }

        public function toSwf():ByteArray {
            var abc:ByteArray = newBytes();
            abc.writeShort(16);
            abc.writeShort(46);
            writePool(abc, ints);
            writePool(abc, []);
            writePool(abc, doubles);
            writePool(abc, strings);
            writePool(abc, namespaces);
            writePool(abc, []);
            writePool(abc, multinames);
            u30(abc, methods.length);
            for each (var method:ByteArray in methods) {
                abc.writeBytes(method);
            }
            u30(abc, 0);
            u30(abc, classes.length);
            var cls:Object;
            for each (cls in classes) {
                abc.writeBytes(cls.instance);
            }
            for each (cls in classes) {
                abc.writeBytes(cls.statics);
            }
            u30(abc, scripts.length);
            for each (var script:Object in scripts) {
                u30(abc, script.init);
                abc.writeBytes(script.traits);
            }
            u30(abc, bodies.length);
            for each (var body:ByteArray in bodies) {
                abc.writeBytes(body);
            }

            var tags:ByteArray = newBytes();
            // Empty stage size, frame rate and frame count.
            tags.writeByte(0);
            tags.writeShort(24 << 8);
            tags.writeShort(1);
            // FileAttributes
            tags.writeShort(69 << 6 | 4);
            tags.writeInt(8);
            // DoABC
            tags.writeShort(82 << 6 | 0x3f);
            tags.writeInt(abc.length + 5);
            tags.writeInt(1);
            tags.writeByte(0);
            tags.writeBytes(abc);
            // ShowFrame and End
            tags.writeShort(1 << 6);
            tags.writeShort(0);

            var swf:ByteArray = newBytes();
            swf.writeUTFBytes("FWS");
            swf.writeByte(43);
            swf.writeInt(tags.length + 8);
            swf.writeBytes(tags);
            return swf;
        }

        private function writeTraits(traits:Array):ByteArray {
            var bytes:ByteArray = newBytes();
            u30(bytes, traits.length);
            for each (var t:Object in traits) {
                u30(bytes, multiname(t.name));
                bytes.writeByte(TRAIT_KINDS[t.kind] | (t.attributes || 0) << 4);
                u30(bytes, t.id || 0);
                if (t.kind == "slot" || t.kind == "const") {
                    u30(bytes, type(t.type));
                    u30(bytes, t.value ? t.value[0] : 0);
                    if (t.value && t.value[0] != 0) {
                        bytes.writeByte(t.value[1]);
                    }
                } else if (t.kind == "class") {
                    u30(bytes, t.index);
                } else {
                    u30(bytes, t.index != null ? t.index : addMethod(t.method));
                }
            }
            return bytes;
        }

        private function assemble(source:String):ByteArray {
            var bytes:ByteArray = newBytes();
            var labels:Object = {};
            var references:Array = [];
            for each (var token:String in source.split(" ")) {
                var rest:String = token.substr(1);
                switch (token.charAt(0)) {
                    case "@":
                        u30(bytes, multiname(rest));
                        break;
                    case "'":
                        u30(bytes, string(rest.substr(0, rest.length - 1)));
                        break;
                    case "#":
                        u30(bytes, int_(int(rest)));
                        break;
                    case "%":
                        u30(bytes, double(Number(rest)));
                        break;
                    case "+":
                    case "-":
                        s24(bytes, int(token.charAt(0) == "+" ? rest : token));
                        break;
                    case ">":
                        references.push([bytes.position, rest]);
                        s24(bytes, 0);
                        break;
                    default:
                        if (token.charAt(token.length - 1) == ":") {
                            labels[token.substr(0, token.length - 1)] = bytes.position;
                        } else if (token in OPCODES) {
                            bytes.writeByte(OPCODES[token]);
                        } else if (!isNaN(Number(token))) {
                            u30(bytes, uint(token));
                        } else {
                            throw new Error("Unknown token: " + token);
                        }
                        break;
                }
            }
            for each (var reference:Array in references) {
                bytes.position = reference[0];
                s24(bytes, labels[reference[1]] - reference[0] - 3);
            }
            return bytes;
        }

        private function writePool(bytes:ByteArray, entries:Array):void {
            u30(bytes, entries.length == 0 ? 0 : entries.length + 1);
            for each (var entry:Object in entries) {
                bytes.writeBytes(entry.bytes);
            }
        }

        private function intern(pool:Array, key:String, bytes:ByteArray):uint {
            for (var i:int = 0; i < pool.length; i++) {
                if (pool[i].key == key) {
                    return i + 1;
                }
            }
            return pool.push({key: key, bytes: bytes});
        }

        public function int_(value:int):uint {
            var bytes:ByteArray = newBytes();
            u30(bytes, uint(value));
            return intern(ints, String(value), bytes);
        }

        public function double(value:Number):uint {
            var bytes:ByteArray = newBytes();
            bytes.writeDouble(value);
            return intern(doubles, String(value), bytes);
        }

        public function string(value:String):uint {
            var bytes:ByteArray = newBytes();
            var utf8:ByteArray = newBytes();
            utf8.writeUTFBytes(value);
            u30(bytes, utf8.length);
            bytes.writeBytes(utf8);
            return intern(strings, "'" + value, bytes);
        }

        public function multiname(name:String):uint {
            var parts:Array = name.split("::");
            var ns:ByteArray = newBytes();
            ns.writeByte(0x16);
            u30(ns, string(parts.length > 1 ? parts[0] : ""));
            var bytes:ByteArray = newBytes();
            if (name == "[]") {
                // RTQNameL
                bytes.writeByte(0x11);
            } else {
                bytes.writeByte(0x07);
                u30(bytes, intern(namespaces, parts.length > 1 ? parts[0] : "", ns));
                u30(bytes, string(parts[parts.length - 1]));
            }
            return intern(multinames, name, bytes);
        }

        private function type(name:String):uint {
            return name == null || name == "*" ? 0 : multiname(name);
        }

        private static function or(value:*, defaultValue:uint):uint {
            return value === undefined ? defaultValue : value;
        }

        private static function newBytes():ByteArray {
            var bytes:ByteArray = new ByteArray();
            bytes.endian = Endian.LITTLE_ENDIAN;
            return bytes;
        }

        private static function s24(bytes:ByteArray, value:int):void {
            bytes.writeByte(value);
            bytes.writeShort(value >> 8);
        }

        private static function u30(bytes:ByteArray, value:uint):void {
            while (value >= 0x80) {
                bytes.writeByte(value & 0x7f | 0x80);
                value >>>= 7;
            }
            bytes.writeByte(value);
        }
    }
}
