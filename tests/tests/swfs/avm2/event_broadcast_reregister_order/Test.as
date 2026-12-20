package {
  import flash.display.MovieClip;
  import flash.display.Sprite;
  import flash.events.Event;

  // Tests the order of enterFrame and exitFrame listeners as objects remove
  // and re-add them. Each line lists the listeners that ran since the last.
  public class Test extends MovieClip {
    private var tick:int = 0;
    private var exitOrder:Array = [];
    private var enterOrder:Array = [];
    private var notes:Array = [];
    private var clock:Sprite = new Sprite();
    private var other:Sprite = new Sprite();
    private var idle:Sprite = new Sprite();

    public function Test() {
      trace("constructor: root adds and removes enterFrame and exitFrame listeners");
      addEventListener(Event.ENTER_FRAME, unusedListener);
      removeEventListener(Event.ENTER_FRAME, unusedListener);
      addEventListener(Event.EXIT_FRAME, unusedListener);
      removeEventListener(Event.EXIT_FRAME, unusedListener);

      trace("stage adds listeners, then root adds listeners");
      stage.addEventListener(Event.ENTER_FRAME, onStageEnterFrame1);
      stage.addEventListener(Event.ENTER_FRAME, onStageEnterFrame2);
      stage.addEventListener(Event.EXIT_FRAME, onStageExitFrame);
      addEventListener(Event.ENTER_FRAME, onRootEnterFrame);
      addEventListener(Event.EXIT_FRAME, onRootExitFrame);
      clock.addEventListener(Event.FRAME_CONSTRUCTED, printOrder);
    }

    private function unusedListener(e:Event):void {
      trace("unused listener ran");
    }

    private function printOrder(e:Event):void {
      trace("exitFrame [" + exitOrder.join(" ") + "], enterFrame [" + enterOrder.join(" ") + "]");
      for each (var note:String in notes) {
        trace("  " + note);
      }
      exitOrder = [];
      enterOrder = [];
      notes = [];
      if (tick == 14) {
        clock.removeEventListener(Event.FRAME_CONSTRUCTED, printOrder);
        trace("done");
      }
    }

    private function onOtherEnterFrame(e:Event):void { enterOrder.push("other"); }
    private function onIdleEnterFrame(e:Event):void { enterOrder.push("idle"); }

    private function onStageEnterFrame1(e:Event):void {
      enterOrder.push("stage1");
      if (tick == 9) {
        notes.push("during the stage's enterFrame, root removes its enterFrame listener and re-adds it");
        removeEventListener(Event.ENTER_FRAME, onRootEnterFrame);
        addEventListener(Event.ENTER_FRAME, onRootEnterFrame);
      } else if (tick == 11) {
        notes.push("during the stage's enterFrame, idle, which had no listeners, adds an enterFrame listener");
        idle.addEventListener(Event.ENTER_FRAME, onIdleEnterFrame);
      }
    }
    private function onStageEnterFrame2(e:Event):void { enterOrder.push("stage2"); }
    private function onStageExitFrame(e:Event):void { exitOrder.push("stage"); }
    private function onRootExitFrame(e:Event):void { exitOrder.push("root"); }

    private function onRootEnterFrame(e:Event):void {
      tick++;
      enterOrder.push("root");
      if (tick == 2) {
        notes.push("stage removes both of its enterFrame listeners and re-adds them");
        stage.removeEventListener(Event.ENTER_FRAME, onStageEnterFrame1);
        stage.removeEventListener(Event.ENTER_FRAME, onStageEnterFrame2);
        stage.addEventListener(Event.ENTER_FRAME, onStageEnterFrame1);
        stage.addEventListener(Event.ENTER_FRAME, onStageEnterFrame2);
      } else if (tick == 4) {
        notes.push("stage removes one of its two enterFrame listeners and re-adds it");
        stage.removeEventListener(Event.ENTER_FRAME, onStageEnterFrame1);
        stage.addEventListener(Event.ENTER_FRAME, onStageEnterFrame1);
      } else if (tick == 6) {
        notes.push("root removes its enterFrame listener and re-adds it");
        removeEventListener(Event.ENTER_FRAME, onRootEnterFrame);
        addEventListener(Event.ENTER_FRAME, onRootEnterFrame);
      } else if (tick == 8) {
        notes.push("root removes its exitFrame listener; other adds an enterFrame listener");
        removeEventListener(Event.EXIT_FRAME, onRootExitFrame);
        other.addEventListener(Event.ENTER_FRAME, onOtherEnterFrame);
      } else if (tick == 9) {
        notes.push("root re-adds its exitFrame listener");
        addEventListener(Event.EXIT_FRAME, onRootExitFrame);
      } else if (tick == 14) {
        other.removeEventListener(Event.ENTER_FRAME, onOtherEnterFrame);
        idle.removeEventListener(Event.ENTER_FRAME, onIdleEnterFrame);
        removeEventListener(Event.ENTER_FRAME, onRootEnterFrame);
        removeEventListener(Event.EXIT_FRAME, onRootExitFrame);
        stage.removeEventListener(Event.ENTER_FRAME, onStageEnterFrame1);
        stage.removeEventListener(Event.ENTER_FRAME, onStageEnterFrame2);
        stage.removeEventListener(Event.EXIT_FRAME, onStageExitFrame);
      }
    }
  }
}
