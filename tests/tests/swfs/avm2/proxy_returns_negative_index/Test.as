// NOTE: The p-code of this test was edited

package {
    import flash.display.MovieClip;
    import flash.utils.ByteArray;

    public class Test extends MovieClip {
        public function Test() {
            trace(hasnext(new ProxyExtender(), 5));
        }

        public function hasnext(value:*, index:int):* {
            // Replace with the `hasnext` op
            return hasnext!(value, index);
        }
    }
}

import flash.utils.Proxy;
import flash.utils.flash_proxy;

use namespace flash_proxy;

dynamic class ProxyExtender extends Proxy {
    public function ProxyExtender() {
        super();
    }

    override flash_proxy function nextNameIndex(index:int) : int {
        trace("Called nextNameIndex: " + index);
        return -26;
    }
}
