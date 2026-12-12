package flash.display {
    [API("662")]
    public final class GraphicsTrianglePath implements IGraphicsPath, IGraphicsData {
        [Ruffle(NativeAccessible)]
        private var _culling:String;

        [Ruffle(NativeAccessible)]
        public var indices:Vector.<int>;

        [Ruffle(NativeAccessible)]
        public var uvtData:Vector.<Number>;

        [Ruffle(NativeAccessible)]
        public var vertices:Vector.<Number>;

        public function GraphicsTrianglePath(
            vertices:Vector.<Number> = null,
            indices:Vector.<int> = null,
            uvtData:Vector.<Number> = null,
            culling:String = "none"
        ) {
            if (!isCulling(culling)) {
                Error.throwError(ArgumentError, 2008, "culling");
            }

            this._culling = culling;
            this.indices = indices;
            this.uvtData = uvtData;
            this.vertices = vertices;
        }

        public function get culling():String {
            return this._culling;
        }
        public function set culling(value:String):void {
            if (!isCulling(value)) {
                Error.throwError(ArgumentError, 2008, "culling");
            }

            this._culling = value;
        }

        private static function isCulling(value:String):Boolean {
            return value == TriangleCulling.NONE ||
                value == TriangleCulling.POSITIVE ||
                value == TriangleCulling.NEGATIVE;
        }
    }
}
