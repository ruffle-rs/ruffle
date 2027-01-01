package {
    import flash.display.BlendMode;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.events.Event;
    import flash.filters.DropShadowFilter;

    [SWF(width="250", height="100", backgroundColor="#FFFFFF")]
    public class Test extends Sprite {
        private var contents:Array = [];

        public function Test() {
            // Row 0: a visible shape in each mask. Row 1: an invisible one.
            for (var row:int = 0; row < 2; row++) {
                // Columns: no effect, blended, cached, filtered, cached and blended.
                addCell(row, 0, new Sprite());

                var blended:Sprite = new Sprite();
                blended.blendMode = BlendMode.MULTIPLY;
                addCell(row, 1, blended);

                var cached:Sprite = new Sprite();
                cached.cacheAsBitmap = true;
                addCell(row, 2, cached);

                var filtered:Sprite = new Sprite();
                filtered.filters = [new DropShadowFilter(8, 0, 0, 1, 0, 0)];
                addCell(row, 3, filtered);

                var both:Sprite = new Sprite();
                both.blendMode = BlendMode.MULTIPLY;
                both.cacheAsBitmap = true;
                addCell(row, 4, both);
            }

            addEventListener(Event.ENTER_FRAME, removeMasks);
        }

        // Adds a red square, masked by an L shape inside `holder`.
        private function addCell(row:int, column:int, holder:Sprite):void {
            var shape:Shape = new Shape();
            shape.graphics.beginFill(0x4080FF);
            shape.graphics.drawRect(10, 10, 20, 8);
            shape.graphics.drawRect(10, 18, 8, 12);
            shape.visible = row == 0;
            holder.addChild(shape);

            var mask:Sprite = new Sprite();
            mask.addChild(holder);

            var content:Shape = new Shape();
            content.graphics.beginFill(0xFF4040);
            content.graphics.drawRect(0, 0, 40, 40);
            content.mask = mask;
            contents.push(content);

            var cell:Sprite = new Sprite();
            cell.x = 5 + column * 50;
            cell.y = 5 + row * 50;
            cell.addChild(content);
            cell.addChild(mask);
            addChild(cell);
        }

        private function removeMasks(event:Event):void {
            for each (var content:Shape in contents) {
                content.mask = null;
            }
        }
    }
}
