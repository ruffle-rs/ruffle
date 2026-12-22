package {
    import flash.display.GraphicsPath;
    import flash.display.Loader;
    import flash.display.MovieClip;
    import flash.net.URLRequest;

    // Calls GraphicsPath.cubicCurveTo from a root SWF of version 12, then
    // from a child SWF of a higher version. See graphics_data_properties for
    // a root of version 13.
    public class Test extends MovieClip {
        public function Test() {
            var path:GraphicsPath = new GraphicsPath();
            try {
                path["cubicCurveTo"](1, 2, 3, 4, 5, 6);
                trace("root cubicCurveTo: commands=" + path.commands + " data=" + path.data);
            } catch (e:Error) {
                trace("root cubicCurveTo: " + Object(e).constructor);
                trace(e.getStackTrace());
            }

            var loader:Loader = new Loader();
            loader.load(new URLRequest("child.swf"));
        }
    }
}
