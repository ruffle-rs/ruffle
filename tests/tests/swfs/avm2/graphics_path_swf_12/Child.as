package {
    import flash.display.GraphicsPath;
    import flash.display.Sprite;

    // Calls cubicCurveTo from a SWF of a higher version than the root.
    public class Child extends Sprite {
        public function Child() {
            var path:GraphicsPath = new GraphicsPath();
            try {
                path.cubicCurveTo(1, 2, 3, 4, 5, 6);
                trace("child cubicCurveTo: commands=" + path.commands + " data=" + path.data);
            } catch (e:Error) {
                trace("child cubicCurveTo: " + Object(e).constructor);
                trace(e.getStackTrace());
            }
        }
    }
}
