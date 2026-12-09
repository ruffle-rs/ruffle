// This SWF test is hand-compiled using as3compile (https://github.com/swftools/swftools)
// Compilation command: `as3compile test.as -T 11 -M Test`
// as3compile produces `callpropvoid` opcode instead of `getproperty` + `call` like i.e. mxmlc
// Vector.<Function> is not tested because as3compile does not support this syntax

package {
    import flash.display.Sprite;
    public class Test extends Sprite {
        public function Test() {
            var callbacks = new Array();
            callbacks.push(function() { trace("called callbacks[0]"); });
            callbacks.push(function() { trace("called callbacks[1]"); });

            callbacks[0]();
            callbacks["1"]();
        }
    }
}
