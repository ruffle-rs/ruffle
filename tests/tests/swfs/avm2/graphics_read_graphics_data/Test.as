package {

import flash.display.*;
import flash.events.Event;
import flash.geom.Matrix;
import flash.utils.getQualifiedClassName;

public class Test extends MovieClip {
    public var timelineShape:Shape;
    private var done:Boolean = false;

    public function Test() {
        addEventListener(Event.ENTER_FRAME, onEnterFrame);
    }

    private function onEnterFrame(event:Event):void {
        if (done) {
            return;
        }
        done = true;

        testScriptDrawing();
        testGradient();
        testRecurse();
        testTimelineShape();
    }

    private function testScriptDrawing():void {
        var shape:Shape = new Shape();
        shape.graphics.beginFill(0xff0000, 0.5);
        shape.graphics.moveTo(1, 2);
        shape.graphics.lineTo(11, 2);
        shape.graphics.curveTo(15, 6, 11, 10);
        shape.graphics.cubicCurveTo(9.3, 11.7, 4.9, 8.3, 1.4, 10.3);
        shape.graphics.moveTo(30, 30);
        shape.graphics.cubicCurveTo(40, 30, 20, 30, 30, 30);
        shape.graphics.endFill();

        shape.graphics.lineStyle(2, 0x00ff00, 0.5, true, "none", "square", "miter", 4);
        shape.graphics.moveTo(3, 4);
        shape.graphics.lineTo(13, 14);
        shape.graphics.lineTo(3, 4);

        describe("script", shape.graphics.readGraphicsData(false));
    }

    private function testGradient():void {
        var shape:Shape = new Shape();
        var matrix:Matrix = new Matrix();
        matrix.createGradientBox(20, 10, 0, 5, 6);
        shape.graphics.beginGradientFill(
            "radial",
            [0xff0000, 0x0000ff],
            [0.25, 1],
            [0, 255],
            matrix,
            "reflect",
            "linearRGB",
            0.5
        );
        shape.graphics.drawRect(0, 0, 20, 10);
        shape.graphics.endFill();

        describe("gradient", shape.graphics.readGraphicsData(false));
    }

    private function testRecurse():void {
        var parent:Sprite = new Sprite();
        var childSprite:Sprite = new Sprite();
        childSprite.x = 10;
        childSprite.y = 20;
        childSprite.scaleX = 2;
        childSprite.scaleY = 0.5;
        var child:Shape = new Shape();
        child.x = 1;
        child.y = 2;
        child.graphics.beginFill(0x0000ff, 1);
        child.graphics.drawRect(1, 2, 3, 4);
        child.graphics.endFill();
        child.graphics.lineStyle(2, 0x00ff00, 1);
        child.graphics.moveTo(1, 2);
        child.graphics.lineTo(4, 6);
        childSprite.addChild(child);
        parent.addChild(childSprite);

        describe("recurse-false", parent.graphics.readGraphicsData(false));
        describe("recurse-true", parent.graphics.readGraphicsData(true));
    }

    private function testTimelineShape():void {
        var shape:Shape = getChildByName("timelineShape") as Shape;
        if (shape == null) {
            trace("timeline missing");
            return;
        }
        describe("timeline", shape.graphics.readGraphicsData(false));
    }

    private function describe(label:String, graphicsData:Vector.<IGraphicsData>):void {
        trace(label + " length=" + graphicsData.length);
        for each (var item:IGraphicsData in graphicsData) {
            if (item is GraphicsSolidFill) {
                var solid:GraphicsSolidFill = item as GraphicsSolidFill;
                trace(" solid color=" + solid.color + " alpha=" + solid.alpha);
            } else if (item is GraphicsGradientFill) {
                var gradient:GraphicsGradientFill = item as GraphicsGradientFill;
                trace(" gradient type=" + gradient.type +
                    " colors=" + gradient.colors +
                    " alphas=" + gradient.alphas +
                    " ratios=" + gradient.ratios +
                    " matrix=" + matrixString(gradient.matrix) +
                    " spread=" + gradient.spreadMethod +
                    " interpolation=" + gradient.interpolationMethod +
                    " focal=" + gradient.focalPointRatio);
            } else if (item is GraphicsPath) {
                var path:GraphicsPath = item as GraphicsPath;
                trace(" path winding=" + path.winding + " commands=" + path.commands + " data=" + path.data);
            } else if (item is GraphicsStroke) {
                var stroke:GraphicsStroke = item as GraphicsStroke;
                trace(" stroke thickness=" + stroke.thickness +
                    " pixelHinting=" + stroke.pixelHinting +
                    " scaleMode=" + stroke.scaleMode +
                    " caps=" + stroke.caps +
                    " joints=" + stroke.joints +
                    " miter=" + stroke.miterLimit +
                    " fill=" + fillString(stroke.fill));
            } else if (item is GraphicsEndFill) {
                trace(" endFill");
            } else {
                trace(" unknown " + getQualifiedClassName(item));
            }
        }
    }

    private function fillString(fill:IGraphicsFill):String {
        if (fill == null) {
            return "null";
        }
        if (fill is GraphicsSolidFill) {
            var solid:GraphicsSolidFill = fill as GraphicsSolidFill;
            return "solid(" + solid.color + "," + solid.alpha + ")";
        }
        if (fill is GraphicsGradientFill) {
            return "gradient";
        }
        return getQualifiedClassName(fill);
    }

    private function matrixString(matrix:Matrix):String {
        if (matrix == null) {
            return "null";
        }
        return matrix.a + "," + matrix.b + "," + matrix.c + "," + matrix.d + "," + matrix.tx + "," + matrix.ty;
    }
}

}
