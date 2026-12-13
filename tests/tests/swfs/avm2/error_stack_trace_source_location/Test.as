package {
	import flash.display.Sprite;

	public class Test extends Sprite {
		public function Test() {
			try {
				outer();
			} catch (e:Error) {
				trace(e.getStackTrace());
			}

			try {
				var f:Function = function():void {
					throw new Error("from closure");
				};
				f();
			} catch (e:Error) {
				trace(e.getStackTrace());
			}
		}

		private function outer():void {
			inner();
		}

		private function inner():void {
			throw new Error("boom");
		}
	}
}
