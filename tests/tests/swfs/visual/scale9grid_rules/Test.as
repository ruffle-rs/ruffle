package {
    import flash.display.Bitmap;
    import flash.display.BitmapData;
    import flash.display.CapsStyle;
    import flash.display.DisplayObject;
    import flash.display.GradientType;
    import flash.display.JointStyle;
    import flash.display.LineScaleMode;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.geom.Matrix;
    import flash.geom.Rectangle;

    [SWF(width="410", height="490", backgroundColor="#202020")]
    public class Test extends Sprite {
        private static const GRID:Rectangle = new Rectangle(10, 10, 10, 10);

        public function Test() {
            // Row 0: a grid, no grid, skewed by 1/4096, skewed by 2/4096, flipped.
            place(0, 0, scaled(gridded(art(new Sprite()))));
            place(1, 0, scaled(art(new Sprite())));
            place(2, 0, skewed(gridded(art(new Sprite())), 2, 1 / 4096));
            place(3, 0, skewed(gridded(art(new Sprite())), 2, 2 / 4096));
            var flipped:Sprite = gridded(art(new Sprite()));
            flipped.scaleX = -2;
            flipped.scaleY = 2;
            flipped.x = 60;
            place(4, 0, flipped);

            // Row 1: a grid touching an edge, a shape's own grid, a gridded sprite as a mask,
            // a gridded sprite under a plain mask, a drawn sprite.
            var refused:Sprite = art(new Sprite());
            try {
                refused.scale9Grid = new Rectangle(0, 10, 20, 10);
            } catch (e:ArgumentError) {
            }
            place(0, 1, scaled(refused));
            var shape:Shape = art(new Shape());
            shape.scale9Grid = GRID;
            place(1, 1, scaled(shape));
            var masked:Shape = rect(0x40A060, 60);
            var mask:Sprite = scaled(gridded(art(new Sprite())));
            place(2, 1, masked);
            place(2, 1, mask);
            masked.mask = mask;
            var maskee:Sprite = scaled(gridded(art(new Sprite())));
            var plainMask:Shape = rect(0xFFFFFF, 70);
            place(3, 1, maskee);
            place(3, 1, plainMask);
            maskee.mask = plainMask;
            place(4, 1, drawn(scaled(gridded(art(new Sprite())))));

            // Row 2: children under a gridded parent.
            var container:Sprite = new Sprite();
            container.addChild(scaled(gridded(art(new Sprite()))));
            place(0, 2, drawn(container));
            place(1, 2, scaled(gridded(parentOf(art(new Shape())))));
            place(2, 2, scaled(gridded(parentOf(art(new Sprite())))));
            var pixels:BitmapData = new BitmapData(30, 30, true, 0);
            pixels.draw(art(new Shape()));
            place(3, 2, scaled(gridded(parentOf(new Bitmap(pixels)))));
            var cached:Shape = art(new Shape());
            cached.cacheAsBitmap = true;
            place(4, 2, scaled(gridded(parentOf(cached))));

            // Row 3: a grandchild, curves, a normal line, an unscaled line, a gradient along a line.
            var grandparent:Sprite = art(new Sprite());
            var middle:Sprite = new Sprite();
            middle.x = 32;
            middle.addChild(art(new Shape()));
            grandparent.addChild(middle);
            place(0, 3, scaled(gridded(grandparent)));
            place(1, 3, scaled(gridded(curved(new Sprite()))));
            // Hides the outside of the bulging curve.
            var curveCover:Shape = rect(0x202020, 10);
            curveCover.scaleY = 7;
            curveCover.x = -10;
            curveCover.y = -5;
            place(1, 3, curveCover);
            place(2, 3, scaled(gridded(parentOf(line(new Shape(), LineScaleMode.NORMAL)))));
            place(3, 3, scaled(gridded(parentOf(line(new Shape(), LineScaleMode.NONE)))));
            place(4, 3, scaled(gridded(gradientLine(art(new Sprite())))));

            // Row 4: a drawn child of a gridded parent, the same with its own grid, a gradient
            // across a line, a fill begun before a move, a thin line.
            // The parents are never placed; only their children are drawn.
            var drawnChild:Shape = art(new Shape());
            scaled(gridded(parentOf(drawnChild)));
            place(0, 4, drawn(drawnChild));
            var drawnGridded:Shape = gridded(art(new Shape()));
            drawnGridded.scaleX = 2;
            scaled(gridded(parentOf(drawnGridded)));
            place(1, 4, drawn(drawnGridded));
            place(2, 4, scaled(gridded(gradientLine(art(new Sprite()), Math.PI / 2))));
            place(3, 4, scaled(gridded(movedFill(new Sprite()))));
            place(4, 4, thinLine());

            // Row 5: a gridded sprite inside a mask, a tiny child, a rotated child, a flipped
            // child with a gradient, a parent stretched far past the stage's right edge.
            var green:Shape = rect(0x40A060, 70);
            var inMask:Sprite = scaled(gridded(art(new Sprite())));
            var maskHolder:Sprite = parentOf(inMask);
            place(0, 5, green);
            place(0, 5, maskHolder);
            green.mask = maskHolder;
            var tiny:Shape = art(new Shape(), 4096);
            tiny.scaleX = tiny.scaleY = 1 / 4096;
            place(1, 5, scaled(gridded(parentOf(tiny))));
            var rotated:Shape = new Shape();
            rotated.graphics.lineStyle(4, 0xE04020, 1, false, "normal", null, JointStyle.MITER);
            rotated.graphics.drawRect(4, 4, 22, 22);
            rotated.rotation = 90;
            rotated.x = 30;
            place(2, 5, scaled(gridded(parentOf(rotated))));
            var mirrored:Shape = gradientRect(new Shape());
            mirrored.scaleX = -1;
            mirrored.x = 30;
            var mirroredParent:Sprite = gridded(parentOf(mirrored));
            mirroredParent.scaleX = 2;
            place(3, 5, mirroredParent);
            var stretched:Sprite = new Sprite();
            stretched.addChild(rect(0x3366CC, 20));
            stretched.addChild(rect(0xE04020, 20)).x = 20;
            stretched.addChild(rect(0x40A060, 20)).x = 40;
            stretched.scale9Grid = new Rectangle(20, 5, 20, 10);
            stretched.scaleX = 20;
            place(4, 5, stretched);
        }

        private function place(column:int, row:int, object:DisplayObject):DisplayObject {
            object.x += 10 + column * 80;
            object.y += 10 + row * 80;
            addChild(object);
            return object;
        }

        private static function gridded(target:*):* {
            target.scale9Grid = GRID;
            return target;
        }

        private static function scaled(object:*):* {
            object.scaleX = object.scaleY = 2;
            return object;
        }

        private static function skewed(object:Sprite, scale:Number, skew:Number):Sprite {
            object.transform.matrix = new Matrix(scale, skew, 0, scale);
            return object;
        }

        private static function parentOf(child:DisplayObject):Sprite {
            var parent:Sprite = new Sprite();
            parent.addChild(child);
            return parent;
        }

        private static function drawn(source:DisplayObject):Bitmap {
            var pixels:BitmapData = new BitmapData(60, 60, true, 0);
            pixels.draw(source, new Matrix(2, 0, 0, 2));
            return new Bitmap(pixels);
        }

        private static function rect(color:uint, size:Number):Shape {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(color);
            shape.graphics.drawRect(0, 0, size, size);
            return shape;
        }

        // A 30x30 square with a 6x6 notch cut from its top left corner, `scale` times larger.
        private static function art(target:*, scale:Number = 1):* {
            target.graphics.beginFill(0xD0D8E0);
            target.graphics.moveTo(6 * scale, 0);
            target.graphics.lineTo(30 * scale, 0);
            target.graphics.lineTo(30 * scale, 30 * scale);
            target.graphics.lineTo(0, 30 * scale);
            target.graphics.lineTo(0, 6 * scale);
            target.graphics.lineTo(6 * scale, 6 * scale);
            target.graphics.lineTo(6 * scale, 0);
            target.graphics.endFill();
            return target;
        }

        private static function gradientRect(shape:Shape):Shape {
            var box:Matrix = new Matrix();
            box.createGradientBox(30, 30);
            shape.graphics.beginGradientFill(GradientType.LINEAR, [0xE04020, 0x2040E0], [1, 1], [0, 255], box);
            shape.graphics.drawRect(0, 0, 30, 30);
            return shape;
        }

        // A 30x30 square. Its left side is a curve bulging out; its right side a curve with
        // the control point on the line.
        private static function curved(sprite:Sprite):Sprite {
            sprite.graphics.beginFill(0xD0D8E0);
            sprite.graphics.moveTo(0, 0);
            sprite.graphics.lineTo(30, 0);
            sprite.graphics.curveTo(30, 15, 30, 30);
            sprite.graphics.lineTo(0, 30);
            sprite.graphics.curveTo(-8, 15, 0, 0);
            sprite.graphics.endFill();
            return sprite;
        }

        // A 60x60 square scaled to half, with a 4 px line across its middle.
        private static function line(shape:Shape, scaleMode:String):Shape {
            shape.graphics.beginFill(0xD0D8E0);
            shape.graphics.drawRect(0, 0, 60, 60);
            shape.graphics.endFill();
            shape.graphics.lineStyle(4, 0xE04020, 1, false, scaleMode, CapsStyle.NONE);
            shape.graphics.moveTo(0, 30);
            shape.graphics.lineTo(60, 30);
            shape.scaleX = shape.scaleY = 0.5;
            return shape;
        }

        private static function gradientLine(sprite:Sprite, rotation:Number = 0):Sprite {
            var box:Matrix = new Matrix();
            box.createGradientBox(30, 30, rotation);
            sprite.graphics.lineStyle(4, 0, 1, false, LineScaleMode.NORMAL, CapsStyle.NONE);
            sprite.graphics.lineGradientStyle(GradientType.LINEAR, [0xE04020, 0x2040E0], [1, 1], [0, 255], box);
            sprite.graphics.moveTo(0, 20);
            sprite.graphics.lineTo(30, 20);
            return sprite;
        }

        // A gradient fill begun where the pen is, which moves before drawing.
        private static function movedFill(sprite:Sprite):Sprite {
            var box:Matrix = new Matrix();
            box.createGradientBox(30, 30, Math.PI / 2);
            sprite.graphics.beginGradientFill(GradientType.LINEAR, [0xE04020, 0x2040E0], [1, 1], [0, 255], box);
            sprite.graphics.moveTo(0, 20);
            sprite.graphics.lineTo(30, 20);
            sprite.graphics.lineTo(30, 30);
            sprite.graphics.lineTo(0, 30);
            sprite.graphics.lineTo(0, 20);
            sprite.graphics.endFill();
            // Makes the sprite's bounds 30x30.
            sprite.graphics.beginFill(0xD0D8E0);
            sprite.graphics.drawRect(0, 0, 30, 1);
            return sprite;
        }

        // A shape scaled to half with a 1 px line, under a grid, magnified 20 times.
        private static function thinLine():Sprite {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(0xD0D8E0);
            shape.graphics.drawRect(0, 0, 4, 4);
            shape.graphics.endFill();
            shape.graphics.lineStyle(1, 0xE04020, 1, false, LineScaleMode.NORMAL, CapsStyle.NONE);
            shape.graphics.moveTo(0, 2);
            shape.graphics.lineTo(4, 2);
            shape.scaleX = shape.scaleY = 0.5;
            var parent:Sprite = parentOf(shape);
            parent.scale9Grid = new Rectangle(0.5, 0.5, 1, 1);
            parent.scaleX = parent.scaleY = 1.5;
            var magnified:Sprite = parentOf(parent);
            magnified.scaleX = magnified.scaleY = 20;
            return magnified;
        }
    }
}
