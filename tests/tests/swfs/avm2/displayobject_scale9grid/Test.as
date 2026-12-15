package {
    import flash.display.Bitmap;
    import flash.display.BitmapData;
    import flash.display.MovieClip;
    import flash.display.Shape;
    import flash.display.SimpleButton;
    import flash.display.Sprite;
    import flash.geom.Matrix;
    import flash.geom.Matrix3D;
    import flash.geom.Rectangle;
    import flash.media.Video;
    import flash.text.engine.ElementFormat;
    import flash.text.engine.TextBlock;
    import flash.text.engine.TextElement;
    import flash.text.engine.TextLine;
    import flash.text.TextField;

    public class Test extends MovieClip {
        public function Test() {
            gridValues();
            rotatedAndFlipped();
            in3D();
            strokes();
            children();
            text();
            buttons();
            scaleAndSkew();
            betweenTwips();
            nonFiniteMatrices();
            objectTypes();
            childTypes();
            changedAfterwards();
        }

        private static function gridValues():void {
            var box:Sprite = square(new Sprite());
            trySetGrid("inside", box, new Rectangle(20, 20, 20, 20));
            trySetGrid("null", box, null);

            trySetGrid("touching the left edge", box, new Rectangle(0, 20, 20, 20));
            trySetGrid("touching the bottom edge", box, new Rectangle(20, 20, 20, 40));
            trySetGrid("outside", box, new Rectangle(70, 70, 10, 10));
            trySetGrid("zero width", box, new Rectangle(20, 20, 0, 20));
            trySetGrid("negative width", box, new Rectangle(30, 20, -10, 20));

            trySetGrid("fractions", box, new Rectangle(10.02, 10.02, 20.97, 20.97));
            trySetGrid("right edge on half a twip", box, new Rectangle(0.125, 20, 59.5, 20));
            trySetGrid("half pixels", box, new Rectangle(10.5, 10.5, 39.5, 39.5));
            trySetGrid("three quarter pixels", box, new Rectangle(10.75, 10.75, 39.75, 39.75));
        }

        private static function rotatedAndFlipped():void {
            var box:Sprite = square(new Sprite());
            box.rotation = 30;
            trySetGrid("rotated", box, new Rectangle(20, 20, 20, 20));
            box.rotation = 0;
            box.scaleX = -1;
            trySetGrid("flipped", box, new Rectangle(20, 20, 20, 20));
            box.scaleX = 1;
            box.scaleY = -1;
            trySetGrid("flipped vertically", box, new Rectangle(20, 20, 20, 20));
            box.scaleY = 1;
            box.rotation = 180;
            trySetGrid("rotated 180", box, new Rectangle(20, 20, 20, 20));
            box.rotation = 0;
        }

        private static function in3D():void {
            var in3d:Sprite = square(new Sprite());
            in3d.rotation = 30;
            in3d.z = 0;
            trySetGrid("rotated, then z set", in3d, new Rectangle(20, 20, 20, 20));
            in3d.transform.matrix = new Matrix(-1, 0, 0, 1);
            trySetGrid("flipped by transform.matrix after z", in3d, new Rectangle(20, 20, 20, 20));
            trySetGrid("z set, outside", withZ(square(new Sprite())), new Rectangle(70, 70, 10, 10));
            trySetGrid("z set, touching the left edge", withZ(square(new Sprite())), new Rectangle(0, 20, 20, 20));
            trySetGrid("z set, zero width", withZ(square(new Sprite())), new Rectangle(20, 20, 0, 20));
            var flipped3d:Sprite = withZ(square(new Sprite()));
            flipped3d.scaleX = -1;
            trySetGrid("z set, then flipped", flipped3d, new Rectangle(20, 20, 20, 20));
            var turned3d:Sprite = withZ(square(new Sprite()));
            turned3d.rotation = 180;
            trySetGrid("z set, then rotated 180", turned3d, new Rectangle(20, 20, 20, 20));
            var flat3d:Sprite = withZ(square(new Sprite()));
            flat3d.scaleX = 0;
            trySetGrid("z set, then zero scale x", flat3d, new Rectangle(20, 20, 20, 20));
            var viaMatrix3d:Sprite = square(new Sprite());
            viaMatrix3d.transform.matrix3D = new Matrix3D();
            viaMatrix3d.rotation = 30;
            trySetGrid("matrix3D set, then rotated", viaMatrix3d, new Rectangle(20, 20, 20, 20));
            var cleared3d:Sprite = withZ(square(new Sprite()));
            cleared3d.rotation = 30;
            cleared3d.transform.matrix3D = null;
            trySetGrid("rotated with z, then matrix3D null", cleared3d, new Rectangle(20, 20, 20, 20));
            cleared3d.rotation = 30;
            trySetGrid("matrix3D null, then rotated", cleared3d, new Rectangle(20, 20, 20, 20));
            var copied3d:Sprite = square(new Sprite());
            copied3d.transform = in3dRotated().transform;
            trySetGrid("transform copied from a rotated object with z", copied3d, new Rectangle(20, 20, 20, 20));
        }

        private static function strokes():void {
            var stroked:Sprite = new Sprite();
            stroked.graphics.lineStyle(16, 0xFF0000);
            stroked.graphics.drawRect(0, 0, 60, 60);
            trySetGrid("over the stroke", stroked, new Rectangle(-4, 20, 40, 20));
            trySetGrid("negative fraction, over the stroke", stroked, new Rectangle(-0.75, 20, 40, 20));
        }

        private static function children():void {
            var parent:Sprite = new Sprite();
            var child:Shape = Shape(square(new Shape()));
            child.x = 100;
            parent.addChild(child);
            trySetGrid("child, its own coordinates", parent, new Rectangle(20, 20, 20, 20));
            trySetGrid("child, moved", parent, new Rectangle(120, 20, 20, 20));
            var parent3d:Sprite = new Sprite();
            var child3d:Shape = Shape(square(new Shape()));
            child3d.x = 100;
            child3d.z = 0;
            parent3d.addChild(child3d);
            trySetGrid("child with z, its own coordinates", parent3d, new Rectangle(20, 20, 20, 20));
            trySetGrid("child with z, moved", parent3d, new Rectangle(120, 20, 20, 20));
            trySetGrid("child with z, scaled 2x", withChild(withZ(square(new Shape())), 2, 0), new Rectangle(70, 20, 20, 20));
            trySetGrid("child with z, scaled 0.5x", withChild(withZ(square(new Shape())), 0.5, 0), new Rectangle(35, 20, 20, 20));
            var moved3d:Matrix3D = new Matrix3D();
            moved3d.appendTranslation(100, 0, 0);
            var childMatrix3d:Shape = Shape(square(new Shape()));
            childMatrix3d.transform.matrix3D = moved3d;
            var parentMatrix3d:Sprite = new Sprite();
            parentMatrix3d.addChild(childMatrix3d);
            trySetGrid("child with matrix3D, its own coordinates", parentMatrix3d, new Rectangle(20, 20, 20, 20));
            trySetGrid("child with matrix3D, moved", parentMatrix3d, new Rectangle(120, 20, 20, 20));
            trySetGrid("child scaled 2x", withChild(square(new Shape()), 2, 0), new Rectangle(70, 20, 20, 20));
            trySetGrid("child scaled 0.5x", withChild(square(new Shape()), 0.5, 0), new Rectangle(35, 20, 20, 20));
            trySetGrid("child mirrored", withChild(square(new Shape()), -1, 0), new Rectangle(-40, 20, 20, 20));
            trySetGrid("child rotated 45", withChild(square(new Shape()), 1, 45), new Rectangle(-30, 20, 20, 20));
            var circle:Shape = new Shape();
            circle.graphics.beginFill(0x3366CC);
            circle.graphics.drawCircle(0, 0, 30);
            trySetGrid("circle child rotated 45", withChild(circle, 1, 45), new Rectangle(-40, -5, 4, 10));

            var grandparent:Sprite = new Sprite();
            var middle:Sprite = new Sprite();
            middle.addChild(square(new Shape()));
            grandparent.addChild(middle);
            trySetGrid("grandchild", grandparent, new Rectangle(20, 20, 20, 20));
        }

        private static function text():void {
            var block:TextBlock = new TextBlock(new TextElement("Text", new ElementFormat()));
            var line:TextLine = block.createTextLine(null, 300);
            line.y = 100;
            var withLine:Sprite = square(new Sprite());
            withLine.addChild(line);
            trySetGrid("text line child below", withLine, new Rectangle(20, 20, 20, 40));

            var field:TextField = new TextField();
            field.width = 60;
            field.height = 60;
            trySetGrid("text field", field, new Rectangle(20, 20, 20, 20));
        }

        private static function buttons():void {
            var button:SimpleButton = new SimpleButton(square(new Shape()), square(new Shape()),
                square(new Shape()), square(new Shape()));
            trySetGrid("button", button, new Rectangle(20, 20, 20, 20));
            trySetGrid("button, outside", button, new Rectangle(200, 200, 10, 10));
            trySetGrid("button without states", new SimpleButton(), new Rectangle(20, 20, 20, 20));
            trySetGrid("button with only a hit state",
                new SimpleButton(null, null, null, square(new Shape())), new Rectangle(20, 20, 20, 20));
            trySetGrid("button with only an up state",
                new SimpleButton(square(new Shape()), null, null, null), new Rectangle(20, 20, 20, 20));
            var bigHit:Shape = new Shape();
            bigHit.graphics.beginFill(0x3366CC);
            bigHit.graphics.drawRect(0, 0, 200, 200);
            trySetGrid("button, inside the hit state only",
                new SimpleButton(square(new Shape()), null, null, bigHit), new Rectangle(100, 20, 20, 20));
            var movedState:Shape = Shape(square(new Shape()));
            movedState.x = 100;
            trySetGrid("button, moved state",
                new SimpleButton(movedState, null, null, square(new Shape())), new Rectangle(120, 20, 20, 20));
            var movedAgain:Shape = Shape(square(new Shape()));
            movedAgain.x = 100;
            trySetGrid("button, moved state, grid in its own coordinates",
                new SimpleButton(movedAgain, null, null, square(new Shape())), new Rectangle(20, 20, 20, 20));
            trySetGrid("button with only an over and a hit state",
                new SimpleButton(null, square(new Shape()), null, square(new Shape())), new Rectangle(20, 20, 20, 20));
            trySetGrid("button with only a down and a hit state",
                new SimpleButton(null, null, square(new Shape()), square(new Shape())), new Rectangle(20, 20, 20, 20));
            trySetGrid("button, inside the up state only",
                new SimpleButton(drawn(0), drawn(100), null, drawn(0)), new Rectangle(20, 20, 20, 20));
            var holder:Sprite = new Sprite();
            holder.addChild(square(new Shape()));
            trySetGrid("button, sprite up state holding a shape",
                new SimpleButton(holder, null, null, square(new Shape())), new Rectangle(20, 20, 20, 20));
            trySetGrid("button, sprite up state with its own graphics",
                new SimpleButton(square(new Sprite()), null, null, square(new Shape())), new Rectangle(20, 20, 20, 20));
        }

        private static function scaleAndSkew():void {
            var tiny:Sprite = square(new Sprite());
            tiny.transform.matrix = new Matrix(0.0001, 1 / 4096, 1 / 4096, 0.0001);
            trySetGrid("scale 0.0001 skewed", tiny, new Rectangle(20, 20, 20, 20));
            tiny.transform.matrix = new Matrix(1.4e-45, 0, 0, 1.4e-45);
            trySetGrid("smallest float scale", tiny, new Rectangle(20, 20, 20, 20));
            tiny.transform.matrix = new Matrix(-1.4e-45, 0, 0, 1);
            trySetGrid("smallest negative float scale x", tiny, new Rectangle(20, 20, 20, 20));
            tiny.transform.matrix = new Matrix(0, 0, 0, 1);
            trySetGrid("zero scale x", tiny, new Rectangle(20, 20, 20, 20));
            tiny.transform.matrix = new Matrix(1, 0, 0, 0);
            trySetGrid("zero scale y", tiny, new Rectangle(20, 20, 20, 20));
            tiny.transform.matrix = new Matrix(-0, 0, 0, 1);
            trySetGrid("negative zero scale x", tiny, new Rectangle(20, 20, 20, 20));
            tiny.transform.matrix = new Matrix(1, 0, 0, -0);
            trySetGrid("negative zero scale y", tiny, new Rectangle(20, 20, 20, 20));
            tiny.transform.matrix = new Matrix(2, -0, -0, 2);
            trySetGrid("negative zero skew", tiny, new Rectangle(20, 20, 20, 20));
            tiny.transform.matrix = new Matrix(1 / 4096, 1 / 4096, 1 / 4096, 1 / 4096);
            trySetGrid("singular matrix", tiny, new Rectangle(20, 20, 20, 20));
            var skewed:Sprite = square(new Sprite());
            skewed.transform.matrix = new Matrix(2, 0, 1 / 4096, 2);
            trySetGrid("matrix c = 1/4096", skewed, new Rectangle(20, 20, 20, 20));
            skewed.transform.matrix = new Matrix(2, 0, 2 / 4096, 2);
            trySetGrid("matrix c = 2/4096", skewed, new Rectangle(20, 20, 20, 20));
            // The next float32 after 1/4096.
            var nextFloat:Number = 1 / 4096 * (1 + Math.pow(2, -23));
            skewed.transform.matrix = new Matrix(2, 0, nextFloat, 2);
            trySetGrid("matrix c = next float after 1/4096", skewed, new Rectangle(20, 20, 20, 20));
            skewed.transform.matrix = new Matrix(2, 0, -nextFloat, 2);
            trySetGrid("matrix c = next float after -1/4096", skewed, new Rectangle(20, 20, 20, 20));
            skewed.transform.matrix = new Matrix(2, -1 / 4096, 0, 2);
            trySetGrid("matrix b = -1/4096", skewed, new Rectangle(20, 20, 20, 20));
            skewed.transform.matrix = new Matrix(2, -nextFloat, 0, 2);
            trySetGrid("matrix b = next float after -1/4096", skewed, new Rectangle(20, 20, 20, 20));
            skewed.transform.matrix = new Matrix(2, NaN, 0, 2);
            trySetGrid("matrix b = NaN", skewed, new Rectangle(20, 20, 20, 20));
            skewed.transform.matrix = new Matrix(2, 0, NaN, 2);
            trySetGrid("matrix c = NaN", skewed, new Rectangle(20, 20, 20, 20));
        }

        private static function betweenTwips():void {
            trySetGrid("left edge half a twip in", square(new Sprite()), new Rectangle(0.025, 20, 20, 20));
            var moved:Sprite = new Sprite();
            moved.graphics.beginFill(0x3366CC);
            moved.graphics.drawRect(0.1, 0, 60, 60);
            trySetGrid("left edge half a twip past the bounds", moved, new Rectangle(0.125, 20, 20, 20));
            trySetGrid("right edge half a twip in", square(new Sprite()), new Rectangle(20, 20, 39.975, 20));

            trySetGrid("bounds -1 twip, grid -0.5 twip", drawn(-0.05), new Rectangle(-0.025, 20, 20, 20));
            trySetGrid("bounds -2 twips, grid -1.5 twips", drawn(-0.1), new Rectangle(-0.075, 20, 20, 20));
            trySetGrid("bounds -3 twips, grid -2.5 twips", drawn(-0.15), new Rectangle(-0.125, 20, 20, 20));

            // In twips, 20 to a pixel.
            var edge:int = 0x7FFFFFF;
            trySetGrid("x 6710886.3", square(new Sprite()), new Rectangle((edge - 1) / 20, 20, 20, 20));
            trySetGrid("x 6710886.35", square(new Sprite()), new Rectangle(edge / 20, 20, 20, 20));
            trySetGrid("x 6710886.4", square(new Sprite()), new Rectangle((edge + 1) / 20, 20, 20, 20));
            trySetGrid("drawn at 6710886.35", drawn(edge / 20), new Rectangle((edge + 400) / 20, 20, 20, 20));
            trySetGrid("drawn at 6710886.3", drawn((edge - 1) / 20), new Rectangle((edge + 399) / 20, 20, 20, 20));
        }

        private static function nonFiniteMatrices():void {
            trySetGrid("matrix a = NaN", withMatrix(new Matrix(NaN, 0, 0, 1)), new Rectangle(20, 20, 20, 20));
            trySetGrid("matrix a = Infinity", withMatrix(new Matrix(Infinity, 0, 0, 1)), new Rectangle(20, 20, 20, 20));
            trySetGrid("matrix a = -Infinity", withMatrix(new Matrix(-Infinity, 0, 0, 1)), new Rectangle(20, 20, 20, 20));
            trySetGrid("matrix d = NaN", withMatrix(new Matrix(1, 0, 0, NaN)), new Rectangle(20, 20, 20, 20));
            trySetGrid("matrix b = 1/4096 + 2^-42",
                withMatrix(new Matrix(2, 1 / 4096 * (1 + Math.pow(2, -30)), 0, 2)), new Rectangle(20, 20, 20, 20));
            trySetGrid("matrix b = 1/4096 - 2^-42",
                withMatrix(new Matrix(2, 1 / 4096 * (1 - Math.pow(2, -30)), 0, 2)), new Rectangle(20, 20, 20, 20));
        }

        private static function objectTypes():void {
            var bitmap:Bitmap = new Bitmap(new BitmapData(60, 60, false, 0x3366CC));
            trySetGrid("bitmap, inside", bitmap, new Rectangle(20, 20, 20, 20));
            trySetGrid("bitmap, touching the left edge", bitmap, new Rectangle(0, 20, 20, 20));
            trySetGrid("bitmap, outside", bitmap, new Rectangle(70, 70, 10, 10));
            trySetGrid("video, inside", new Video(), new Rectangle(20, 20, 20, 20));
            trySetGrid("video, outside", new Video(), new Rectangle(400, 20, 20, 20));
            var bigBlock:TextBlock = new TextBlock(new TextElement("Text Text Text", new ElementFormat(null, 40)));
            trySetGrid("text line", bigBlock.createTextLine(null, 300), new Rectangle(5, -20, 10, 10));
            trySetGrid("empty sprite", new Sprite(), new Rectangle(20, 20, 20, 20));
            trySetGrid("empty shape", new Shape(), new Rectangle(0, 0, 0, 0));
        }

        private static function childTypes():void {
            var bigField:TextField = new TextField();
            bigField.width = 200;
            bigField.height = 200;
            trySetGrid("text field child", parentOf(bigField, 0), new Rectangle(20, 20, 20, 20));
            trySetGrid("empty shape child, moved", parentOf(new Shape(), 100, square(new Sprite())), new Rectangle(20, 20, 20, 20));
            var hidden:Shape = Shape(square(new Shape()));
            hidden.visible = false;
            trySetGrid("invisible child, moved", parentOf(hidden, 100), new Rectangle(120, 20, 20, 20));
            var transparent:Shape = Shape(square(new Shape()));
            transparent.alpha = 0;
            trySetGrid("alpha 0 child, moved", parentOf(transparent, 100), new Rectangle(120, 20, 20, 20));
            var maskParent:Sprite = new Sprite();
            var masked:Shape = Shape(square(new Shape()));
            var masker:Shape = Shape(square(new Shape()));
            masker.x = 100;
            maskParent.addChild(masked);
            maskParent.addChild(masker);
            masked.mask = masker;
            trySetGrid("mask child, moved", maskParent, new Rectangle(120, 20, 20, 20));
            var scrolled:Sprite = square(new Sprite());
            scrolled.scrollRect = new Rectangle(0, 0, 30, 30);
            trySetGrid("scrollRect child, grid past the scrollRect", parentOf(scrolled, 0), new Rectangle(40, 20, 10, 10));
            var bitmapChild:Bitmap = new Bitmap(new BitmapData(60, 60, false, 0x3366CC));
            bitmapChild.scaleX = 2;
            trySetGrid("bitmap child scaled 2x", parentOf(bitmapChild, 0), new Rectangle(70, 20, 20, 20));
            var withOwn:Sprite = parentOf(square(new Sprite()), 100, square(new Sprite()));
            trySetGrid("own graphics and a moved child, grid on the child", withOwn, new Rectangle(120, 20, 20, 20));
            trySetGrid("own graphics and a moved child, grid across both", withOwn, new Rectangle(20, 20, 120, 20));
            trySetGrid("own graphics and a moved child, grid in the gap", withOwn, new Rectangle(70, 20, 20, 20));
        }

        private static function changedAfterwards():void {
            var later:Sprite = square(new Sprite());
            later.scale9Grid = new Rectangle(20, 20, 20, 20);
            later.rotation = 30;
            trace("rotated after the grid: " + later.scale9Grid);
            later.graphics.clear();
            trace("cleared after the grid: " + later.scale9Grid);
        }

        private static function square(target:*):* {
            target.graphics.beginFill(0x3366CC);
            target.graphics.drawRect(0, 0, 60, 60);
            return target;
        }

        private static function withZ(target:*):* {
            target.z = 0;
            return target;
        }

        private static function in3dRotated():Sprite {
            var rotated:Sprite = withZ(square(new Sprite()));
            rotated.rotation = 30;
            return rotated;
        }

        private static function withChild(child:Shape, scaleX:Number, rotation:Number):Sprite {
            child.scaleX = scaleX;
            child.rotation = rotation;
            var parent:Sprite = new Sprite();
            parent.addChild(child);
            return parent;
        }

        private static function drawn(x:Number):Sprite {
            var drawing:Sprite = new Sprite();
            drawing.graphics.beginFill(0x3366CC);
            drawing.graphics.drawRect(x, 0, 60, 60);
            return drawing;
        }

        private static function withMatrix(matrix:Matrix):Sprite {
            var transformed:Sprite = square(new Sprite());
            transformed.transform.matrix = matrix;
            return transformed;
        }

        private static function parentOf(child:*, x:Number, parent:Sprite = null):Sprite {
            if (parent == null) {
                parent = new Sprite();
            }
            child.x = x;
            parent.addChild(child);
            return parent;
        }

        private static function trySetGrid(name:String, target:*, grid:Rectangle):void {
            try {
                target.scale9Grid = grid;
                trace(name + ": " + target.scale9Grid);
            } catch (e:Error) {
                trace(name + ": " + e.name + " " + e.errorID + ", kept " + target.scale9Grid);
            }
        }
    }
}
