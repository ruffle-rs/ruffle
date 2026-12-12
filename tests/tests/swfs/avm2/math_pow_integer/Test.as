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

function show(base:Number, exponent:Number):void {
	trace("Math.pow(" + base + ", " + exponent + ") = " + bits(Math.pow(base, exponent)));
}

function run():void {
	// Whole powers are multiplied out, so they need not be the nearest double.
	for each (var base:Number in [1.01, 0.9, 3.7, -3.7, 7.000001]) {
		for each (var power:Number in [2, 3, 5, 10, 17, 100, -3, -100]) {
			show(base, power);
		}
	}

	// The ends of the int range, overflow and underflow.
	show(2, 1024);
	show(0.5, 1024);
	show(1e160, 2);
	show(1e160, -2);
	show(2, 2147483647);
	show(2, -2147483647);
	show(-2, 2147483648);
	show(0, -1);
	show(0, -2);
	show(-2, 0.5);

	// Zero, infinite and NaN powers and bases.
	show(Infinity, 0);
	show(-Infinity, 0);
	show(NaN, 0);
	show(2, NaN);
	show(NaN, Infinity);
	show(NaN, -Infinity);
	show(1, Infinity);
	show(-1, -Infinity);
	show(0.5, Infinity);
	show(2, -Infinity);
	show(-Infinity, 2);
	show(-Infinity, 3);
	show(-Infinity, -2);
	show(-Infinity, -3);
	show(-Infinity, 0.5);
	show(-Infinity, 1.5);
	show(-Infinity, 2147483648);
	show(Infinity, -0.5);
}
