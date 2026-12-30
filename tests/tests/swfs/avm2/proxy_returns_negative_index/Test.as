// NOTE: The p-code of this test was edited

package {
    import flash.display.MovieClip;
    import flash.utils.ByteArray;

    public class Test extends MovieClip {
        public function Test() {
            trace(hasnext(new ProxyExtender(), 0));
            trace(hasnext2(new ProxyExtender(), 0));

            var iterable:ProxyExtender = new ProxyExtender();
            for (var key in iterable) {
                trace("key is " + key);
            }
        }

        public function hasnext(value:*, index:int):* {
            // Replace with the `hasnext` op
            return hasnext!(value, index);
        }

        public function hasnext2(value:*, index:int):* {
            // Replace with the `hasnext2` op
            hasnext2!(value, index);
            return index;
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

    override flash_proxy function nextNameIndex(index:int):int {
        trace("Called nextNameIndex: " + index);
        if (index == 0) {
            return -5;
        } else {
            return index + 1;
        }
    }

    override flash_proxy function nextName(index:int):String {
        trace("Called nextName: " + index);
        return "name-" + index;
    }
}
