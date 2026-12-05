package
{
    import flash.display.Sprite;

    public class Test extends Sprite
    {
        public function Test()
        {
            new Cases().run(0x7edcba95, 16777619, 0xfedcba95, 16777619, 0x7edcba95);
            trace("done");
        }
    }
}

// The product of these numbers is too large for a Number to hold exactly, so
// multiplying them as 32-bit integers and as Numbers gives different low bits.
//
// The numbers are passed in as parameters: when the JIT knows the values of
// both numbers (constants in locals), it multiplies them itself, as Numbers.
class Cases
{
    private var intField:int;
    private var uintField:uint;
    private var numberField:Number;
    private static var staticInt:int;

    private function takesInt(value:int):int
    {
        return value;
    }

    private function returnsInt(a:int, b:int):int
    {
        return a * b;
    }

    private function returnsNumber(a:int, b:int):Number
    {
        return a * b;
    }

    public function run(a:int, b:int, ua:uint, ub:uint, na:Number):void
    {
        var any:* = a;

        trace("// Converted to an integer right away");
        trace("(int * int) & mask: " + ((a * b) & 0xffffffff));
        trace("(int * int) | 0: " + ((a * b) | 0));
        trace("(int * int) ^ 0: " + ((a * b) ^ 0));
        trace("(int * int) >> 0: " + ((a * b) >> 0));
        trace("(int * int) >>> 0: " + ((a * b) >>> 0));
        trace("(int * int) << 0: " + ((a * b) << 0));
        trace("~(int * int): " + (~(a * b)));
        trace("int(int * int): " + int(a * b));
        trace("uint(int * int): " + uint(a * b));
        var i:int = a * b;
        trace("var int = int * int: " + i);
        var u:uint = a * b;
        trace("var uint = int * int: " + u);
        trace("(uint * uint) & mask: " + ((ua * ub) & 0xffffffff));
        trace("(uint * int) | 0: " + ((ua * b) | 0));
        u = ua * ub;
        trace("var uint = uint * uint: " + u);
        trace("(int * literal) | 0: " + ((a * 16777619) | 0));
        trace("(literal * int) | 0: " + ((16777619 * a) | 0));
        trace("(int * negative literal) | 0: " + ((a * -16777619) | 0));
        trace("(int * Number literal) | 0: " + ((a * 16777619.0) | 0));
        trace("(int * fractional literal) | 0: " + ((a * 16777619.5) | 0));
        trace("(int * large uint literal) | 0: " + ((a * 0xfedcba95) | 0));
        trace("(int * large Number literal) | 0: " + ((a * 4294967311) | 0));
        trace("mask & (int * int): " + (0xffffffff & (a * b)));

        trace("// Stored to a typed property");
        intField = a * b;
        trace("int field = int * int: " + intField);
        uintField = a * b;
        trace("uint field = int * int: " + uintField);
        numberField = a * b;
        trace("Number field = int * int: " + numberField);
        staticInt = a * b;
        trace("static int = int * int: " + staticInt);
        trace("int parameter: " + takesInt(a * b));
        trace("int return: " + returnsInt(a, b));
        trace("Number return: " + returnsNumber(a, b));

        trace("// Not two integers, or not converted right away");
        trace("(Number * int) | 0: " + ((na * b) | 0));
        trace("(untyped * int) | 0: " + ((any * b) | 0));
        trace("(int * int + int) & mask: " + ((a * b + 12345) & 0xffffffff));
        trace("(int * int * int) | 0: " + ((a * b * 3) | 0));
        trace("(-(int * int)) | 0: " + ((-(a * b)) | 0));
        trace("int * int as Number: " + (a * b));
        var n:Number = a * b;
        trace("var Number = int * int: " + n);

        trace("// In a loop");
        var hash:uint = 0x811c9dc5;
        for (var k:int = 0; k < 4; k++)
        {
            hash ^= k + 60;
            hash = (hash * 0x01000193) & 0xffffffff;
            trace("hash step " + k + ": " + hash);
        }
        var seed:int = 123456789;
        for (k = 0; k < 4; k++)
        {
            seed = (seed * 1103515245 + 12345) & 0x7fffffff;
            trace("generator step " + k + ": " + seed);
        }
        seed = 123456789;
        for (k = 0; k < 4; k++)
        {
            seed = (seed * 1103515245) & 0x7fffffff;
            trace("multiply-only generator step " + k + ": " + seed);
        }
    }
}

// A script initializer is not compiled: it multiplies as Numbers.
var a:int = 0x7edcba95;
var b:int = 16777619;
trace("// In the script initializer");
trace("(int * int) & mask: " + ((a * b) & 0xffffffff));
var i:int = a * b;
trace("var int = int * int: " + i);
