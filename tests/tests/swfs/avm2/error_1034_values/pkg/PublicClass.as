package pkg {
    public class PublicClass {
        // An instance of a class that isn't visible outside of the package.
        public static function createInternal():Object {
            return new InternalClass();
        }

        public static function getInternalClass():Class {
            return InternalClass;
        }

        public static function coerceToInternal(value:*):void {
            var typed:InternalClass = value;
        }
    }
}
