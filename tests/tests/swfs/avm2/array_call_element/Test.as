package {
	import flash.display.Sprite;
	public class Test extends Sprite {
		public function Test() {
			var callbacks = new Array();
			var callCount = 0;
			callbacks.push(function() { callCount++; trace("called callbacks[0]"); });
			callbacks.push(function() { callCount++; trace("called callbacks[1]"); });

			callbacks[0]();
			callbacks["1"]();
			var index = 0;
			callbacks[index]();
			var result = callbacks[1]();
			trace("result: " + result);
			trace("callCount: " + callCount);

			try {
				callbacks[2]();
			} catch (e) {
				trace("callbacks[2]: " + e.errorID);
			}

			callbacks.push("not a function");
			try {
				callbacks[2]();
			} catch (e) {
				trace("callbacks[2] (string): " + e.errorID);
			}
		}
	}
}
