package {
	import flash.display.Sprite;

	public class Test extends Sprite {
		public function Test() {
			run();
		}
	}
}

import flash.utils.ByteArray;

// The exact value, since two results that differ in their last bit can print alike.
function bits(value:Number):String {
	if (isNaN(value)) {
		return "NaN";
	}
	var bytes:ByteArray = new ByteArray();
	bytes.writeDouble(value);
	var hex:String = "";
	for (var i:int = 0; i < 8; i++) {
		var byte:String = bytes[i].toString(16);
		hex += byte.length < 2 ? "0" + byte : byte;
	}
	return hex;
}

function run():void {
	var bases:Array = [0, 1, -1, 2, -2, 0.5, -0.5, 1.01, 0.9, 3.7, -3.7, 10, 7.000001, 1e160,
		Infinity, -Infinity, NaN];
	var exponents:Array = [0, 1, -1, 2, -2, 3, -3, 5, 10, 17, 100, -100, 1024, 2147483647,
		-2147483647, 2147483648, 4294967296, 1e10, 0.5, -0.5, 1.5, 2.5, Infinity, -Infinity, NaN];

	for each (var base:Number in bases) {
		for each (var exponent:Number in exponents) {
			trace("Math.pow(" + base + ", " + exponent + ") = " + bits(Math.pow(base, exponent)));
		}
	}

	// Whole powers are multiplied out, so they need not be the nearest double.
	trace("// 1.01 to each whole power up to 40");
	for (var power:int = 0; power <= 40; power++) {
		trace(power + ": " + bits(Math.pow(1.01, power)) + " " + bits(Math.pow(1.01, -power)));
	}
}
