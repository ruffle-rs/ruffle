package {
    import flash.display.Sprite;
    import flash.utils.describeType;
    import flash.utils.getDefinitionByName;
    import flash.utils.getQualifiedClassName;

    // Tests traits of native classes: the base class, implemented interfaces,
    // parameters of the constructor, and constants.
    public class Test extends Sprite {
        private static const CLASSES:Object = {
            "flash.accessibility": [
                "Accessibility", "AccessibilityImplementation", "AccessibilityProperties", "ISearchableText",
                "ISimpleTextSelection"
            ],
            "flash.concurrent": [
                "Condition", "Mutex"
            ],
            "flash.desktop": [
                "Clipboard", "ClipboardFormats", "ClipboardTransferMode", "IFilePromise", "Icon",
                "InteractiveIcon", "NativeApplication", "NativeDragManager", "NativeDragOptions",
                "NativeProcess", "NativeProcessStartupInfo", "SystemIdleMode"
            ],
            "flash.display": [
                "AVM1Movie", "ActionScriptVersion", "Bitmap", "BitmapData", "BitmapDataChannel",
                "BitmapEncodingColorSpace", "BlendMode", "CapsStyle", "ColorCorrection",
                "ColorCorrectionSupport", "DisplayObject", "DisplayObjectContainer", "FrameLabel",
                "GradientType", "Graphics", "GraphicsBitmapFill", "GraphicsEndFill", "GraphicsGradientFill",
                "GraphicsPath", "GraphicsPathCommand", "GraphicsPathWinding", "GraphicsShaderFill",
                "GraphicsSolidFill", "GraphicsStroke", "GraphicsTrianglePath", "IBitmapDrawable",
                "IDrawCommand", "IGraphicsData", "IGraphicsFill", "IGraphicsPath", "IGraphicsStroke",
                "InteractiveObject", "InterpolationMethod", "JPEGEncoderOptions", "JPEGXREncoderOptions",
                "JointStyle", "LineScaleMode", "Loader", "LoaderInfo", "MorphShape", "MovieClip",
                "NativeMenu", "NativeMenuItem", "NativeWindow", "NativeWindowDisplayState",
                "NativeWindowInitOptions", "NativeWindowSystemChrome", "NativeWindowType",
                "PNGEncoderOptions", "PixelSnapping", "SWFVersion", "Scene", "Screen", "Shader", "ShaderData",
                "ShaderInput", "ShaderJob", "ShaderParameter", "ShaderParameterType", "ShaderPrecision",
                "Shape", "SimpleButton", "SpreadMethod", "Sprite", "Stage", "Stage3D", "StageAlign",
                "StageAspectRatio", "StageDisplayState", "StageOrientation", "StageQuality", "StageScaleMode",
                "TriangleCulling"
            ],
            "flash.display3D": [
                "Context3D", "Context3DBlendFactor", "Context3DBufferUsage", "Context3DClearMask",
                "Context3DCompareMode", "Context3DMipFilter", "Context3DProfile", "Context3DProgramType",
                "Context3DRenderMode", "Context3DStencilAction", "Context3DTextureFilter",
                "Context3DTextureFormat", "Context3DTriangleFace", "Context3DVertexBufferFormat",
                "Context3DWrapMode", "IndexBuffer3D", "Program3D", "VertexBuffer3D"
            ],
            "flash.display3D.textures": [
                "CubeTexture", "RectangleTexture", "Texture", "TextureBase", "VideoTexture"
            ],
            "flash.errors": [
                "EOFError", "IOError", "IllegalOperationError", "InvalidSWFError", "MemoryError",
                "ScriptTimeoutError", "StackOverflowError"
            ],
            "flash.events": [
                "AccelerometerEvent", "ActivityEvent", "AsyncErrorEvent", "AudioOutputChangeEvent",
                "ContextMenuEvent", "DataEvent", "ErrorEvent", "Event", "EventDispatcher", "EventPhase",
                "FocusEvent", "FullScreenEvent", "GameInputEvent", "GestureEvent", "GesturePhase",
                "HTTPStatusEvent", "IEventDispatcher", "IMEEvent", "IOErrorEvent", "InvokeEvent",
                "KeyboardEvent", "MouseEvent", "NativeDragEvent", "NativeWindowBoundsEvent",
                "NativeWindowDisplayStateEvent", "NetDataEvent", "NetFilterEvent", "NetMonitorEvent",
                "NetStatusEvent", "OutputProgressEvent", "PressAndTapGestureEvent", "ProgressEvent",
                "SampleDataEvent", "SecurityErrorEvent", "ShaderEvent", "SoftKeyboardEvent",
                "SoftKeyboardTrigger", "StageVideoAvailabilityEvent", "StageVideoEvent", "StatusEvent",
                "SyncEvent", "TextEvent", "ThrottleEvent", "ThrottleType", "TimerEvent", "TouchEvent",
                "TransformGestureEvent", "UncaughtErrorEvent", "UncaughtErrorEvents", "VideoEvent",
                "VideoTextureEvent"
            ],
            "flash.external": [
                "ExtensionContext", "ExternalInterface"
            ],
            "flash.filesystem": [
                "File", "FileStream"
            ],
            "flash.filters": [
                "BevelFilter", "BitmapFilter", "BitmapFilterQuality", "BitmapFilterType", "BlurFilter",
                "ColorMatrixFilter", "ConvolutionFilter", "DisplacementMapFilter",
                "DisplacementMapFilterMode", "DropShadowFilter", "GlowFilter", "GradientBevelFilter",
                "GradientGlowFilter", "ShaderFilter"
            ],
            "flash.geom": [
                "ColorTransform", "Matrix", "Matrix3D", "Orientation3D", "PerspectiveProjection", "Point",
                "Rectangle", "Transform", "Utils3D", "Vector3D"
            ],
            "flash.globalization": [
                "Collator", "CollatorMode", "CurrencyFormatter", "CurrencyParseResult", "DateTimeFormatter",
                "DateTimeNameContext", "DateTimeNameStyle", "DateTimeStyle", "LastOperationStatus",
                "LocaleID", "NationalDigitsType", "NumberFormatter", "NumberParseResult", "StringTools"
            ],
            "flash.media": [
                "AudioDecoder", "AudioOutputChangeReason", "AudioPlaybackMode", "Camera", "CameraRoll",
                "H264Level", "H264Profile", "ID3Info", "Microphone", "MicrophoneEnhancedMode",
                "MicrophoneEnhancedOptions", "Sound", "SoundChannel", "SoundCodec", "SoundLoaderContext",
                "SoundMixer", "SoundTransform", "StageVideo", "StageVideoAvailability",
                "StageVideoAvailabilityReason", "StageWebView", "Video", "VideoCodec", "VideoStatus",
                "VideoStreamSettings"
            ],
            "flash.net": [
                "DatagramSocket", "FileFilter", "FileReference", "FileReferenceList",
                "IDynamicPropertyOutput", "IDynamicPropertyWriter", "LocalConnection", "NetConnection",
                "NetGroup", "NetGroupReceiveMode", "NetGroupReplicationStrategy", "NetGroupSendMode",
                "NetGroupSendResult", "NetStream", "NetStreamAppendBytesAction", "NetStreamInfo",
                "NetStreamMulticastInfo", "NetStreamPlayOptions", "NetStreamPlayTransitions",
                "ObjectEncoding", "Responder", "SharedObject", "SharedObjectFlushStatus", "Socket",
                "URLLoader", "URLLoaderDataFormat", "URLRequest", "URLRequestDefaults", "URLRequestHeader",
                "URLRequestMethod", "URLStream", "URLVariables", "XMLSocket"
            ],
            "flash.printing": [
                "PrintJob", "PrintJobOptions", "PrintJobOrientation"
            ],
            "flash.profiler": [
                "Telemetry"
            ],
            "flash.sampler": [
                "DeleteObjectSample", "NewObjectSample", "Sample", "StackFrame"
            ],
            "flash.sensors": [
                "Accelerometer", "Geolocation"
            ],
            "flash.system": [
                "ApplicationDomain", "Capabilities", "IME", "IMEConversionMode", "ImageDecodingPolicy",
                "JPEGLoaderContext", "LoaderContext", "MessageChannel", "MessageChannelState", "Security",
                "SecurityDomain", "SecurityPanel", "System", "SystemUpdaterType", "TouchscreenType", "Worker",
                "WorkerDomain", "WorkerState"
            ],
            "flash.text": [
                "AntiAliasType", "CSMSettings", "Font", "FontStyle", "FontType", "GridFitType", "StaticText",
                "StyleSheet", "TextColorType", "TextDisplayMode", "TextExtent", "TextField",
                "TextFieldAutoSize", "TextFieldType", "TextFormat", "TextFormatAlign", "TextFormatDisplay",
                "TextInteractionMode", "TextLineMetrics", "TextRenderer", "TextRun", "TextSnapshot"
            ],
            "flash.text.engine": [
                "BreakOpportunity", "CFFHinting", "ContentElement", "DigitCase", "DigitWidth",
                "EastAsianJustifier", "ElementFormat", "FontDescription", "FontLookup", "FontMetrics",
                "FontPosture", "FontWeight", "GraphicElement", "GroupElement", "JustificationStyle",
                "Kerning", "LigatureLevel", "LineJustification", "RenderingMode", "SpaceJustifier",
                "TabAlignment", "TabStop", "TextBaseline", "TextBlock", "TextElement", "TextJustifier",
                "TextLine", "TextLineCreationResult", "TextLineMirrorRegion", "TextLineValidity",
                "TextRotation", "TypographicCase"
            ],
            "flash.text.ime": [
                "CompositionAttributeRange", "IIMEClient"
            ],
            "flash.trace": [
                "Trace"
            ],
            "flash.ui": [
                "ContextMenu", "ContextMenuBuiltInItems", "ContextMenuClipboardItems", "ContextMenuItem",
                "GameInput", "GameInputControl", "GameInputDevice", "KeyLocation", "Keyboard", "KeyboardType",
                "Mouse", "MouseCursor", "MouseCursorData", "Multitouch", "MultitouchInputMode"
            ],
            "flash.utils": [
                "ByteArray", "CompressionAlgorithm", "Dictionary", "Endian", "IDataInput", "IDataOutput",
                "IExternalizable", "Proxy", "Timer"
            ],
            "flash.xml": [
                "XMLDocument", "XMLNode", "XMLNodeType"
            ]
        };

        public function Test() {
            var packages:Array = [];
            for (var name:String in CLASSES) {
                packages.push(name);
            }
            for each (name in packages.sort()) {
                trace("// " + name);
                for each (var className:String in CLASSES[name]) {
                    try {
                        trace(className + ": " + describe(getDefinitionByName(name + "." + className)));
                    } catch (e:Error) {
                        // Addresses are different every time.
                        trace(className + ": " + Object(e).constructor);
                        trace("  " + e.getStackTrace().replace(/@[0-9a-f]+/, "@address"));
                    }
                }
            }
        }

        private function describe(type:*):String {
            var description:XML = describeType(type);
            var factory:XML = description.factory[0];
            var result:Array = [];

            var values:Array = [];
            for each (var item:XML in factory.extendsClass) {
                values.push(item.@type);
            }
            result.push(values.length > 0 ? "extends " + values.join(" ") : "no base class");

            values = [];
            for each (item in factory.implementsInterface) {
                values.push(item.@type);
            }
            if (values.length > 0) {
                result.push("implements " + values.sort().join(" "));
            }

            values = [];
            for each (item in factory.constructor.parameter) {
                values.push(item.@type + (item.@optional == "true" ? "?" : ""));
            }
            result.push("(" + values.join(", ") + ")");

            values = [];
            for each (item in description.constant) {
                values.push(item.@name + "=" + type[item.@name]);
            }
            if (values.length > 0) {
                result.push(values.sort().join(" "));
            }
            return result.join(", ");
        }
    }
}
