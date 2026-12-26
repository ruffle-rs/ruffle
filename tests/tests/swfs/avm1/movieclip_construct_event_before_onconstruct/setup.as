function Foo() {
    trace("registered constructor");
    this.count = 10;
}

Foo.prototype = new MovieClip();
Object.registerClass("sym", Foo);

MovieClip.prototype.onConstruct = function() {
    trace("onConstruct");

    this.label = "default";
    this.def = "d";
    this.count = 0;
};
