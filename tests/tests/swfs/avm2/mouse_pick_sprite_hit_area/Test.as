package {

import flash.display.Bitmap;
import flash.display.BitmapData;
import flash.display.Sprite;
import flash.events.MouseEvent;

// Each case sits in its own 120x120 cell. The left column (x < 120) is left
// empty, so a click there shows whether an off-stage hitArea is tested in its
// sprite's local space or in stage space.
public class Test extends Sprite {
    public function Test() {
        // A: an empty, off-stage hitArea. The overlay's own drawing and its
        // Bitmap child cover TargetA, but should not be pickable.
        addChild(box("TargetA", 120, 0, 0x00ff00));
        var overlayA:Sprite = box("OverlayA", 140, 20, 0x0000ff, 80, 80);
        var bitmapA:Bitmap = new Bitmap(new BitmapData(40, 40, false, 0xff0000));
        bitmapA.x = 20;
        bitmapA.y = 20;
        overlayA.addChild(bitmapA);
        overlayA.hitArea = new Sprite();
        addChild(overlayA);

        // B: an off-stage hitArea covering the right half of the cell, while
        // the overlay's own drawing covers the left half.
        var overlayB:Sprite = box("OverlayB", 240, 0, 0x0000ff, 50, 120);
        var areaB:Sprite = new Sprite();
        areaB.graphics.beginFill(0x000000);
        areaB.graphics.drawRect(60, 0, 50, 120);
        areaB.graphics.endFill();
        overlayB.hitArea = areaB;
        addChild(overlayB);

        // C: an empty hitArea on a sprite with a mouse-enabled child.
        addChild(box("TargetC", 360, 0, 0x00ff00));
        var overlayC:Sprite = new Sprite();
        overlayC.name = "OverlayC";
        overlayC.x = 360;
        overlayC.addChild(box("ChildC", 20, 20, 0xff00ff, 80, 80));
        overlayC.hitArea = new Sprite();
        addChild(overlayC);

        // D: an empty hitArea on a sprite with a mouse-disabled child.
        addChild(box("TargetD", 120, 120, 0x00ff00));
        var overlayD:Sprite = new Sprite();
        overlayD.name = "OverlayD";
        overlayD.x = 120;
        overlayD.y = 120;
        var childD:Sprite = box("ChildD", 20, 20, 0xff00ff, 80, 80);
        childD.mouseEnabled = false;
        childD.mouseChildren = false;
        overlayD.addChild(childD);
        overlayD.hitArea = new Sprite();
        addChild(overlayD);

        // E: an invisible hitArea on the display list (left half of the cell),
        // while the overlay's own drawing covers the right half.
        var areaE:Sprite = box("AreaE", 240, 120, 0x000000, 50, 120);
        areaE.mouseEnabled = false;
        areaE.visible = false;
        addChild(areaE);
        var overlayE:Sprite = box("OverlayE", 300, 120, 0x0000ff, 50, 120);
        overlayE.hitArea = areaE;
        addChild(overlayE);

        // F: like E, but the overlay is mouse-disabled and sits inside a
        // mouse-enabled parent with no drawing of its own.
        var areaF:Sprite = box("AreaF", 360, 120, 0x000000, 50, 120);
        areaF.mouseEnabled = false;
        areaF.visible = false;
        addChild(areaF);
        var parentF:Sprite = new Sprite();
        parentF.name = "ParentF";
        parentF.x = 360;
        parentF.y = 120;
        var overlayF:Sprite = box("OverlayF", 60, 0, 0x0000ff, 50, 120);
        overlayF.mouseEnabled = false;
        overlayF.hitArea = areaF;
        parentF.addChild(overlayF);
        addChild(parentF);

        // G: like B, but the hitArea is inside a container that is never
        // added to the stage. Positioned in that container's space, it covers
        // the right half of the cell, while the overlay's own drawing covers
        // the left half.
        var containerG:Sprite = new Sprite();
        var areaG:Sprite = box("AreaG", 180, 240, 0x000000, 50, 120);
        containerG.addChild(areaG);
        var overlayG:Sprite = box("OverlayG", 120, 240, 0x0000ff, 50, 120);
        overlayG.hitArea = areaG;
        addChild(overlayG);

        // H: a child with a hitArea inside a parent without one. The parent's
        // own drawing covers the whole cell; the child's drawing covers the
        // left half and its invisible hitArea the right half.
        var areaH:Sprite = box("AreaH", 300, 240, 0x000000, 50, 120);
        areaH.mouseEnabled = false;
        areaH.visible = false;
        addChild(areaH);
        var parentH:Sprite = box("ParentH", 240, 240, 0x00ff00);
        var childH:Sprite = box("ChildH", 0, 0, 0x0000ff, 50, 120);
        childH.hitArea = areaH;
        parentH.addChild(childH);
        addChild(parentH);

        // Report which area was clicked rather than the exact point, so the
        // expected output can be captured in Flash Player by clicking by hand.
        stage.addEventListener(MouseEvent.MOUSE_DOWN, function(e:MouseEvent):void {
            trace("mouseDown in " + areaAt(e.stageX, e.stageY) + ": target=" + e.target.name);
        });
    }

    private static const AREAS:Array = [
        ["A target only", 120, 0, 240, 20],
        ["A overlay", 140, 20, 220, 100],
        ["B drawing", 240, 0, 290, 120],
        ["B hit area", 300, 0, 350, 120],
        ["B hit area in stage space", 60, 0, 110, 120],
        ["C target only", 360, 0, 480, 20],
        ["C child", 380, 20, 460, 100],
        ["D child", 140, 140, 220, 220],
        ["E hit area", 240, 120, 290, 240],
        ["E drawing", 300, 120, 350, 240],
        ["F hit area", 360, 120, 410, 240],
        ["F drawing", 420, 120, 470, 240],
        ["G drawing", 120, 240, 170, 360],
        ["G hit area", 180, 240, 230, 360],
        ["H child drawing", 240, 240, 290, 360],
        ["H child hit area", 300, 240, 350, 360]
    ];

    private function areaAt(x:Number, y:Number):String {
        for each (var area:Array in AREAS) {
            if (x >= area[1] && y >= area[2] && x < area[3] && y < area[4]) {
                return area[0];
            }
        }
        return "no area";
    }

    private function box(name:String, x:Number, y:Number, color:uint, w:Number = 120, h:Number = 120):Sprite {
        var s:Sprite = new Sprite();
        s.name = name;
        s.x = x;
        s.y = y;
        s.graphics.beginFill(color);
        s.graphics.drawRect(0, 0, w, h);
        s.graphics.endFill();
        return s;
    }
}
}
