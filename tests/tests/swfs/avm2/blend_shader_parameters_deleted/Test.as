package {
    import flash.display.BitmapData;
    import flash.display.Shader;
    import flash.display.Shape;
    import flash.display.Sprite;
    import flash.utils.ByteArray;

    [SWF(width="60", height="60", frameRate="1", backgroundColor="#FFFFFF")]
    public class Test extends Sprite {
        [Embed(source="Tint.pbj", mimeType="application/octet-stream")]
        private static const TintBytes:Class;

        public function Test() {
            var scene:Sprite = new Sprite();
            scene.graphics.beginFill(0x336699);
            scene.graphics.drawRect(0, 0, 60, 60);
            scene.graphics.endFill();
            addChild(scene);

            var foreground:Shape = new Shape();
            foreground.graphics.beginFill(0x336699);
            foreground.graphics.drawRect(0, 0, 60, 60);
            foreground.graphics.endFill();
            scene.addChild(foreground);

            var shader:Shader = new Shader(new TintBytes() as ByteArray);
            shader.data.tint.value = [1, 0, 0, 1];

            var deleted:Boolean = delete shader.data["tint"];
            trace("delete tint: " + deleted);
            trace("has tint: " + ("tint" in shader.data));

            foreground.blendShader = shader;
            trace("assignment completed");

            var bitmap:BitmapData = new BitmapData(60, 60, true, 0);
            bitmap.draw(scene);
            trace("pixel: 0x" + bitmap.getPixel32(30, 30).toString(16));
        }
    }
}
