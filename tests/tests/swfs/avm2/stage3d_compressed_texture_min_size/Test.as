package {
    import flash.display.MovieClip;
    import flash.display.Stage3D;
    import flash.display3D.Context3D;
    import flash.events.Event;

    // Creates textures and cube textures in the compressed, compressedAlpha
    // and bgra formats with sides from 1 to 8, around the 4x4 size of a
    // compression block, and traces which ones fail and with what error.
    public class Test extends MovieClip {
        public function Test() {
            var stage3D:Stage3D = stage.stage3Ds[0];
            stage3D.addEventListener(Event.CONTEXT3D_CREATE, function(event:Event):void {
                var ctx:Context3D = stage3D.context3D;
                ctx.enableErrorChecking = true;
                ctx.configureBackBuffer(64, 64, 0, false);

                for each (var format:String in ["compressed", "compressedAlpha", "bgra"]) {
                    for each (var size:Array in [[1, 1], [2, 2], [4, 4], [8, 2], [2, 8], [8, 4]]) {
                        var width:int = size[0];
                        var height:int = size[1];
                        attempt(format + " texture " + width + "x" + height, function():void {
                            ctx.createTexture(width, height, format, false);
                        });
                    }
                    for each (var cube:int in [1, 2, 4]) {
                        attempt(format + " cube " + cube, function():void {
                            ctx.createCubeTexture(cube, format, false);
                        });
                    }
                }
                trace("done");
            });
            stage3D.requestContext3D("auto", "standard");
        }

        private static function attempt(name:String, f:Function):void {
            try {
                f();
                trace(name + ": ok");
            } catch (e:Error) {
                trace(name + ": " + Object(e).constructor + " " + e.errorID + " " + e.message);
            }
        }
    }
}
