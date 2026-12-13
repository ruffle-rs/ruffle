package {
	import flash.display.Sprite;
	import flash.events.Event;
	import flash.events.TimerEvent;
	import flash.events.UncaughtErrorEvent;
	import flash.utils.Timer;

	public class Test extends Sprite {
		private var frame:int = 0;
		private var thrown:*;

		public function Test() {
			loaderInfo.uncaughtErrorEvents.addEventListener(UncaughtErrorEvent.UNCAUGHT_ERROR, onUncaughtError);
			addEventListener(Event.ENTER_FRAME, onEnterFrame);
		}

		private function onUncaughtError(e:UncaughtErrorEvent):void {
			trace("uncaughtError: type=" + e.type + " bubbles=" + e.bubbles + " cancelable=" + e.cancelable);
			trace("  error: " + e.error);
			trace("  error is the thrown value: " + (e.error === thrown));
			trace("  target: " + e.target + ", currentTarget: " + e.currentTarget + ", eventPhase: " + e.eventPhase);
			trace("  target is loaderInfo: " + (e.target === loaderInfo));
			trace("  currentTarget is loaderInfo: " + (e.currentTarget === loaderInfo));
			trace("  target is uncaughtErrorEvents: " + (e.target === loaderInfo.uncaughtErrorEvents));
			// Prevents the error from being reported by the player.
			e.preventDefault();
		}

		private function onEnterFrame(e:Event):void {
			frame++;
			if (frame == 1) {
				trace("Throwing an Error from enterFrame");
				thrown = new Error("from enterFrame");
				throw thrown;
			} else if (frame == 2) {
				trace("Throwing a String from enterFrame");
				thrown = "a string";
				throw thrown;
			} else if (frame == 3) {
				removeEventListener(Event.ENTER_FRAME, onEnterFrame);
				trace("Starting a timer");
				var timer:Timer = new Timer(1, 1);
				timer.addEventListener(TimerEvent.TIMER, onTimer);
				timer.start();
			}
		}

		private function onTimer(e:TimerEvent):void {
			trace("Throwing a RangeError from a timer");
			thrown = new RangeError("from timer");
			throw thrown;
		}
	}
}
