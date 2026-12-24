package {
    import flash.display.BitmapData;
    import flash.display.Shader;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.utils.ByteArray;

    [SWF(width="60", height="60", frameRate="1")]
    public class Test extends Sprite {
        [Embed(source="Tint.pbj", mimeType="application/octet-stream")]
        private static const TintBytes:Class;

        public function Test() {
            var scene:Sprite = new Sprite();
            addChild(scene);

            var background:Shape = new Shape();
            background.graphics.beginFill(0xFF00FF);
            background.graphics.drawRect(0, 0, 60, 60);
            background.graphics.endFill();
            scene.addChild(background);

            var foreground:Shape = new Shape();
            foreground.graphics.beginFill(0x00FF00);
            foreground.graphics.drawRect(0, 0, 60, 60);
            foreground.graphics.endFill();
            scene.addChild(foreground);

            var shader:Shader = new Shader(new TintBytes() as ByteArray);
            shader.data.tint.value = [0, 1, 1, 1];
            foreground.blendShader = shader;

            shader.data.tint.value = [1, 1, 0, 1];
            trace("assigned: " + drawPixel(scene));

            foreground.blendShader = shader;
            trace("reassigned: " + drawPixel(scene));
        }

        private function drawPixel(scene:Sprite):String {
            var bitmap:BitmapData = new BitmapData(60, 60, true, 0);
            bitmap.draw(scene);
            var pixel:uint = bitmap.getPixel32(30, 30);
            bitmap.dispose();
            return "0x" + pixel.toString(16);
        }
    }
}
