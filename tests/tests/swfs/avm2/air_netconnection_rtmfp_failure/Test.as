package
{
    import flash.display.Sprite;
    import flash.events.NetStatusEvent;
    import flash.net.NetConnection;
    import flash.net.NetGroup;
    import flash.utils.setTimeout;

    // A NetGroup without a connected NetConnection, and an RTMFP connection
    // that can't be made.
    public class Test extends Sprite
    {
        private var connection:NetConnection = new NetConnection();
        private var events:int = 0;

        public function Test()
        {
            try
            {
                new NetGroup(null, "G:00");
            }
            catch (e:Error)
            {
                trace("null connection: " + e.errorID);
            }
            try
            {
                new NetGroup(this.connection, "G:00");
            }
            catch (e:Error)
            {
                trace("unconnected: " + e.errorID);
            }
            this.connection.addEventListener(NetStatusEvent.NET_STATUS, this.onStatus);
            setTimeout(this.start, 1);
        }

        private function start():void
        {
            this.connection.connect("rtmfp://invalid.invalid/app");
            trace("after connect: connected=" + this.connection.connected + " uri=" + this.connection.uri);
        }

        private function onStatus(e:NetStatusEvent):void
        {
            this.events++;
            trace("netStatus: " + e.info.code + " " + e.info.level);
            if (this.events > 1)
            {
                return;
            }
            try
            {
                this.connection.connect("rtmfp://invalid.invalid/again");
                trace("connect in handler: no error");
            }
            catch (err:Error)
            {
                trace("connect in handler: " + err.errorID);
            }
            setTimeout(this.finish, 100);
        }

        private function finish():void
        {
            trace("after failure: connected=" + this.connection.connected + " uri=" + this.connection.uri);
            this.connection.close();
            trace("after close: connected=" + this.connection.connected);
            trace("done");
        }
    }
}
