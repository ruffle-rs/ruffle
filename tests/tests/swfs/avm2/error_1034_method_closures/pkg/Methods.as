package pkg {
    public class Methods {
        public static function create():Methods {
            return new Methods();
        }

        public static function getInternalMethod():Function {
            return new InternalMethods().method;
        }

        public static function getInternalStaticMethod():Function {
            return InternalMethods.staticMethod;
        }

        public function method():void {
        }
    }
}
