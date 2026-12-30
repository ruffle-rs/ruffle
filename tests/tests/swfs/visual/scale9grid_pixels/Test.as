package {
    import flash.display.BitmapData;
    import flash.display.CapsStyle;
    import flash.display.DisplayObject;
    import flash.display.Graphics;
    import flash.display.LineScaleMode;
    import flash.display.Shape;
    import flash.display.SimpleButton;
    import flash.display.Sprite;
    import flash.geom.Matrix;
    import flash.geom.Rectangle;

    public class Test extends Sprite {
        public function Test() {
            nestedGrids();
            scaledChildren();
            drawSources();
            masks();
            alphaMasks();
            buttons();
            lines();
            curves();
            bitmapFills();
            gaps();
            changesBetweenDraws();
        }

        private function nestedGrids():void {
            trace("// nested grids");
            testNesting("no grids", false, false);
            testNesting("outer grid", true, false);
            testNesting("inner grid", false, true);
            testNesting("both grids", true, true);
        }

        private function testNesting(name:String, outerGrid:Boolean, innerGrid:Boolean):void {
            var inner:Sprite = bar(new Sprite(), 10);
            inner.addChild(bar(new Shape(), 20));
            if (innerGrid) {
                inner.scale9Grid = new Rectangle(20, 12, 20, 6);
            }
            inner.scaleX = 2;

            var outer:Sprite = new Sprite();
            outer.addChild(bar(new Shape(), 0));
            outer.addChild(inner);
            outer.addChild(bar(new Shape(), 30));
            if (outerGrid) {
                outer.scale9Grid = new Rectangle(20, 5, 20, 30);
            }
            outer.scaleX = 3;

            var root:Sprite = new Sprite();
            root.addChild(outer);
            var pixels:BitmapData = new BitmapData(400, 40, false, 0);
            pixels.draw(root);

            trace(name);
            trace("  shape before: " + bands(pixels, 5));
            trace("  inner drawing: " + bands(pixels, 15));
            trace("  inner shape: " + bands(pixels, 25));
            trace("  shape after: " + bands(pixels, 35));
        }

        // A red, a green and a blue band side by side.
        private function bar(target:*, y:Number):* {
            var colors:Array = [0xFF0000, 0x00FF00, 0x0000FF];
            for (var i:int = 0; i < 3; i++) {
                target.graphics.beginFill(colors[i]);
                target.graphics.drawRect(i * 20, y, 20, 10);
            }
            return target;
        }

        // Returns the widths of the bands in a row of pixels.
        private function bands(pixels:BitmapData, y:int):String {
            var widths:Array = [0, 0, 0];
            for (var x:int = 0; x < pixels.width; x++) {
                var band:int = [0xFF0000, 0x00FF00, 0x0000FF].indexOf(pixels.getPixel(x, y));
                if (band != -1) {
                    widths[band]++;
                }
            }
            return widths.join("/");
        }

        private function scaledChildren():void {
            trace("// scaled children");
            testScaledChild("scale 0.5", 20, new Matrix(0.5, 0, 0, 0.5, 0.25, 0.65), 3);
            testScaledChild("scale 3", 4, new Matrix(3, 0, 0, 3, 0.25, 0.65), 1);
            testScaledChild("scale 3", 4, new Matrix(3, 0, 0, 3, 0.25, 0.65), 3);
            testScaledChild("scale 10", 1, new Matrix(10, 0, 0, 10, 0.25, 0.65), 1);
            testScaledChild("scale 10", 1, new Matrix(10, 0, 0, 10, 0.25, 0.65), 3);
            testScaledChild("scale 40", 0.5, new Matrix(40, 0, 0, 40, 0.25, 0.65), 1);
            testScaledChild("scale 40", 0.5, new Matrix(40, 0, 0, 40, 0.25, 0.65), 3);
            testScaledChild("negative position", 1, new Matrix(10, 0, 0, 10, -0.25, -0.65), 3);
            testScaledChild("uneven scale", 1, new Matrix(10, 0, 0, 3, 0.25, 0.65), 3);
            testScaledChild("flipped", 1, new Matrix(-10, 0, 0, 10, 15.25, 0.65), 3);
            testScaledChild("rotated", 1, new Matrix(0, 10, -10, 0, 15.25, 0.65), 3);
            testScaledChild("rotated, parent's height unscaled", 1, new Matrix(0, 10, -10, 0, 15.25, 0.65), 3, 1);
        }

        private function testScaledChild(name:String, size:Number, matrix:Matrix, parentScale:Number, parentScaleY:Number = 0):void {
            var child:Shape = new Shape();
            child.graphics.beginFill(0x0000FF);
            child.graphics.drawRect(0, 0, size, size);
            child.transform.matrix = matrix;

            var parent:Sprite = new Sprite();
            parent.graphics.beginFill(0xFF0000);
            parent.graphics.drawRect(0, 0, 30, 30);
            parent.addChild(child);
            parent.scale9Grid = new Rectangle(10, 10, 10, 10);
            parent.scaleX = parentScale;
            parent.scaleY = parentScaleY || parentScale;

            var root:Sprite = new Sprite();
            root.addChild(parent);

            // One pixel per twip.
            var pixels:BitmapData = new BitmapData(1900, 1900, false, 0);
            pixels.draw(root, new Matrix(20, 0, 0, 20, 50, 50));
            var blue:Rectangle = pixels.getColorBoundsRect(0xFFFFFF, 0x0000FF);
            blue.offset(-50, -50);
            trace(name + ", parent scale " + parentScale + ": " + blue);
        }

        private function drawSources():void {
            trace("// BitmapData.draw sources");
            testDrawSource("normal line", LineScaleMode.NORMAL, new Matrix());
            testDrawSource("unscaled line", LineScaleMode.NONE, new Matrix());
            testDrawSource("scaled source", LineScaleMode.NORMAL, new Matrix(3, 0, 0, 2));
            testDrawSource("rotated source", LineScaleMode.NORMAL, new Matrix(0, 1, -1, 0));
            testDrawSource("flipped source", LineScaleMode.NORMAL, new Matrix(-1, 0, 0, 1));
        }

        private function testDrawSource(name:String, scaleMode:String, matrix:Matrix):void {
            var source:Sprite = new Sprite();
            source.graphics.beginFill(0xFF0000);
            source.graphics.drawRect(0, 0, 60, 60);
            source.addChild(line(scaleMode, 10, 0, 10, 60));
            source.scale9Grid = new Rectangle(20, 20, 20, 20);
            source.transform.matrix = matrix;
            trace(name + ", vertical: " + blueArea(source));

            source.removeChildAt(0);
            source.addChild(line(scaleMode, 0, 30, 20, 30));
            trace(name + ", horizontal: " + blueArea(source));
        }

        // A line in a shape three times as wide.
        private function line(scaleMode:String, x1:Number, y1:Number, x2:Number, y2:Number):Shape {
            var shape:Shape = new Shape();
            shape.graphics.lineStyle(4, 0x0000FF, 1, false, scaleMode, CapsStyle.NONE);
            shape.graphics.moveTo(x1, y1);
            shape.graphics.lineTo(x2, y2);
            shape.scaleX = 3;
            return shape;
        }

        private function blueArea(source:Sprite):Rectangle {
            // One pixel per twip.
            var pixels:BitmapData = new BitmapData(1200, 1200, false, 0);
            pixels.draw(source, new Matrix(20, 0, 0, 20));
            return pixels.getColorBoundsRect(0xFFFFFF, 0x0000FF);
        }

        private function masks():void {
            trace("// masks");
            testMask("mask off the display list", false, false);
            testMask("mask in the gridded parent", false, true);
            testMask("alpha mask off the display list", true, false);
            testMask("alpha mask in the gridded parent", true, true);
        }

        private function testMask(name:String, alphaMask:Boolean, maskInParent:Boolean):void {
            var masked:Sprite = new Sprite();
            masked.addChild(rect(0xFF0000, 0, 60));
            var mask:Shape = rect(0x00FF00, 10, 40);
            masked.mask = mask;
            masked.cacheAsBitmap = alphaMask;
            mask.cacheAsBitmap = alphaMask;

            var parent:Sprite = new Sprite();
            parent.addChild(rect(0x0000FF, 0, 60));
            parent.addChild(masked);
            if (maskInParent) {
                parent.addChild(mask);
            }
            parent.scale9Grid = new Rectangle(20, 20, 20, 20);
            parent.scaleX = parent.scaleY = 3;

            var root:Sprite = new Sprite();
            root.addChild(parent);
            var pixels:BitmapData = new BitmapData(200, 200, false, 0);
            pixels.draw(root);
            trace(name + ": " + pixels.getColorBoundsRect(0xFFFFFF, 0xFF0000));
        }

        private function rect(color:uint, position:Number, size:Number):Shape {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(color);
            shape.graphics.drawRect(position, position, size, size);
            return shape;
        }

        private function alphaMasks():void {
            trace("// alpha masks");
            var shape:Shape = art(new Shape());
            testAlphaMask("gridded shape", shape, shape, shape);

            var sprite:Sprite = art(new Sprite());
            testAlphaMask("gridded sprite", sprite, sprite, sprite);

            var child:Shape = art(new Shape());
            var parent:Sprite = parentOf(child);
            testAlphaMask("shape in a gridded sprite", child, parent, parent);

            var holder:Sprite = parentOf(art(new Shape()));
            testAlphaMask("gridded sprite with a shape", holder, holder, holder);

            var inner:Sprite = art(new Sprite());
            testAlphaMask("sprite with a gridded sprite", parentOf(inner), inner, inner.parent);
        }

        private function testAlphaMask(name:String, mask:DisplayObject, gridded:DisplayObject, maskRoot:DisplayObject):void {
            gridded.scale9Grid = new Rectangle(20, 20, 20, 20);
            gridded.scaleX = 3;

            var content:Shape = new Shape();
            content.graphics.beginFill(0xFF0000);
            content.graphics.drawRect(0, 0, 180, 60);
            mask.cacheAsBitmap = true;
            content.cacheAsBitmap = true;
            content.mask = mask;

            var root:Sprite = parentOf(content);
            root.addChild(maskRoot);

            var pixels:BitmapData = new BitmapData(180, 60, false, 0);
            pixels.draw(root);
            trace(name + ": " + describe(pixels));
        }

        // The widths of the runs in the middle row, and whether the mask's alpha was used.
        private function describe(pixels:BitmapData):String {
            var widths:Array = [];
            var start:int = 0;
            for (var x:int = 1; x <= pixels.width; x++) {
                if (x == pixels.width || pixels.getPixel(x, 30) != pixels.getPixel(start, 30)) {
                    widths.push(x - start);
                    start = x;
                }
            }

            var red:int = pixels.getPixel(0, 30) >> 16;
            return widths + (red > 0 && red < 0xFF ? ", alpha" : ", no alpha");
        }

        // Two half transparent bars with a gap between them.
        private function art(target:*):* {
            target.graphics.beginFill(0, 0.5);
            target.graphics.drawRect(0, 0, 20, 60);
            target.graphics.drawRect(40, 0, 20, 60);
            target.graphics.endFill();
            return target;
        }

        private function parentOf(child:DisplayObject):Sprite {
            var parent:Sprite = new Sprite();
            parent.addChild(child);
            return parent;
        }

        private function buttons():void {
            trace("// buttons");
            var state:Shape = bar(new Shape(), 10);
            var parent:Sprite = bar(new Sprite(), 0);
            parent.addChild(new SimpleButton(state, state, state, state));
            parent.scale9Grid = new Rectangle(20, 5, 20, 2);
            parent.scaleX = 3;
            var pixels:BitmapData = draw(parentOf(parent), 180, 20, 1);
            trace("gridded sprite: " + bands(pixels, 5));
            trace("button inside it: " + bands(pixels, 15));
        }

        private function lines():void {
            trace("// lines");
            trace("3 px line in a child: " + lineArea(3, 0.51, CapsStyle.NONE, 2, function (g:Graphics):void {
                g.moveTo(4, 30);
                g.lineTo(24, 30);
            }));

            testFlatChild();

            testLine("horizontal", function (g:Graphics):void {
                g.moveTo(12, 15);
                g.lineTo(18, 15);
            });
            testLine("vertical", function (g:Graphics):void {
                g.moveTo(15, 2);
                g.lineTo(15, 28);
            });
            testLine("dot", function (g:Graphics):void {
                g.moveTo(15, 15);
                g.lineTo(15, 15);
            });
            testLine("quadratic loop", function (g:Graphics):void {
                g.moveTo(15, 15);
                g.curveTo(28, 2, 15, 15);
            });
            testLine("cubic loop", function (g:Graphics):void {
                g.moveTo(15, 15);
                g.cubicCurveTo(2, 2, 28, 2, 15, 15);
            });
        }

        // A curved line in a child squashed almost flat.
        private function testFlatChild():void {
            var child:Shape = new Shape();
            child.graphics.lineStyle(3, 0x0000FF);
            child.graphics.moveTo(10000, 0);
            child.graphics.cubicCurveTo(10000, 5000, 20000, 5000, 20000, 0);
            child.transform.matrix = new Matrix(0.001, -0.001, -0.001, 0.0010001, 0, 30);

            var parent:Sprite = parentOf(rect(0xFF0000, 0, 30));
            parent.addChild(child);
            parent.scale9Grid = new Rectangle(10, 10, 10, 10);
            parent.scaleX = parent.scaleY = 2;
            var pixels:BitmapData = draw(parentOf(parent), 80, 80, 1);
            trace("line in a flat child: parent " + pixels.getColorBoundsRect(0xFFFFFF, 0xFF0000));
        }

        private function testLine(name:String, drawLine:Function):void {
            for each (var scale:Number in [0.7, 0.6]) {
                var isDrawn:Boolean = !lineArea(6, 1, CapsStyle.ROUND, scale, drawLine).isEmpty();
                trace(name + ", parent scale " + scale + ": " + (isDrawn ? "drawn" : "not drawn"));
            }
        }

        // Returns the area touched by a line in a child of a gridded sprite.
        private function lineArea(width:Number, childScale:Number, caps:String, parentScale:Number, drawLine:Function):Rectangle {
            var child:Shape = new Shape();
            child.graphics.lineStyle(width, 0x0000FF, 1, false, LineScaleMode.NORMAL, caps);
            drawLine(child.graphics);
            child.scaleX = child.scaleY = childScale;

            var parent:Sprite = parentOf(rect(0xFF0000, 0, 30));
            parent.addChild(child);
            parent.scale9Grid = new Rectangle(10, 10, 10, 10);
            parent.scaleX = parent.scaleY = parentScale;

            // One pixel per twip.
            var pixels:BitmapData = draw(parentOf(parent), 60, 60, 20);
            return pixels.getColorBoundsRect(0x0000FF, 0, false);
        }

        private function curves():void {
            trace("// curves");
            var square:Shape = new Shape();
            square.graphics.beginFill(0x0000FF);
            square.graphics.cubicCurveTo(0, 0, 30, 0, 30, 0);
            square.graphics.cubicCurveTo(30, 0, 30, 30, 30, 30);
            square.graphics.lineTo(0, 30);
            square.graphics.lineTo(0, 0);
            square.scale9Grid = new Rectangle(10, 10, 10, 10);
            square.scaleX = square.scaleY = 2;
            var pixels:BitmapData = draw(parentOf(square), 80, 80, 1);
            trace("straight cubic curves: " + pixels.getColorBoundsRect(0xFFFFFF, 0x0000FF));
        }

        private function bitmapFills():void {
            trace("// bitmap fills");
            var stripes:BitmapData = new BitmapData(60, 10, false, 0x0000FF);
            stripes.fillRect(new Rectangle(0, 0, 10, 10), 0xFF0000);
            stripes.fillRect(new Rectangle(40, 0, 20, 10), 0x00FF00);

            var sprite:Sprite = new Sprite();
            sprite.graphics.beginBitmapFill(stripes);
            sprite.graphics.drawRect(0, 0, 60, 10);
            sprite.scale9Grid = new Rectangle(20, 2, 20, 6);
            sprite.scaleX = 3;
            var pixels:BitmapData = draw(parentOf(sprite), 180, 10, 1);
            trace("middle stripe: " + pixels.getColorBoundsRect(0xFFFFFF, 0x0000FF));
        }

        private function gaps():void {
            trace("// gaps");
            testGap("y = 0", 0);
            testGap("y = 0.05", 0.05);
        }

        // Two blocks two twips apart, shrunk vertically.
        private function testGap(name:String, y:Number):void {
            var blocks:Shape = new Shape();
            blocks.graphics.beginFill(0xFF0000);
            blocks.graphics.drawRect(0, 0, 1, 0.65);
            blocks.graphics.beginFill(0x0000FF);
            blocks.graphics.drawRect(0, 0.75, 1, 1.1);
            blocks.scale9Grid = new Rectangle(0.25, 0.65, 0.5, 0.1);
            blocks.scaleY = 0.4864349365234375;
            blocks.y = y;

            // One pixel per twip.
            var pixels:BitmapData = draw(parentOf(blocks), 1, 1, 20);
            var red:Rectangle = pixels.getColorBoundsRect(0xFFFFFF, 0xFF0000);
            var blue:Rectangle = pixels.getColorBoundsRect(0xFFFFFF, 0x0000FF);
            trace(name + ": " + (blue.top - red.bottom));
        }

        private function changesBetweenDraws():void {
            trace("// changes between draws");
            var sprite:Sprite = bar(new Sprite(), 0);
            sprite.scale9Grid = new Rectangle(20, 2, 20, 6);
            var root:Sprite = parentOf(sprite);
            for each (var scale:Number in [2, 2.5, 1.5, 2]) {
                sprite.scaleX = scale;
                trace("scale " + scale + ": " + bands(draw(root, 180, 10, 1), 5));
            }

            sprite.graphics.beginFill(0xFF0000);
            sprite.graphics.drawRect(50, 0, 10, 10);
            trace("drawn on: " + bands(draw(root, 180, 10, 1), 5));
        }

        private function draw(source:DisplayObject, width:int, height:int, zoom:Number):BitmapData {
            var pixels:BitmapData = new BitmapData(width * zoom, height * zoom, false, 0);
            pixels.draw(source, new Matrix(zoom, 0, 0, zoom));
            return pixels;
        }
    }
}
