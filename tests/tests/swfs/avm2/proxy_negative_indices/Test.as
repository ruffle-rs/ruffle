package {
    import flash.display.MovieClip;
    import flash.utils.ByteArray;

    public class Test extends MovieClip {
        public function Test() {
            new ByteArray().writeObject(new ProxyExtender());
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
        if(index == 0) {
            return -5;
        }
        return index + 1;
    }

    override flash_proxy function nextName(index:int) : String {
        trace("Called nextName: " + index);
        return "prop:" + index;
    }

    override flash_proxy function nextValue(index:int) : * {
        trace("Called nextValue: " + index);
        return "val:" + index;
    }
}
