package {
    import flash.display.Sprite;
    import flash.net.NetConnection;
    import flash.net.NetStream;
    import flash.media.Video;

    // The background colour is the one visual/video/colorconversion/vp6a uses,
    // so that the same expected image shows through the alpha channel here.
    [SWF(width="640", height="480", frameRate="10", backgroundColor="#FF6699")]
    public class Test extends Sprite {
        public function Test() {
            super();

            var nc = new NetConnection();
            nc.connect(null);
            var ns = new NetStream(nc);
            ns.client = new Object();
            ns.client.onMetaData = function(metaData:Object):void {};
            var vid = new Video(640, 480);
            addChild(vid);
            vid.attachNetStream(ns);
            ns.play("test.mp4");
        }
    }
}
