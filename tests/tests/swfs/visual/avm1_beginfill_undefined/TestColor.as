class TestColor {
    var color:Number;
    function TestColor(c:Number) {
        this.color = c;
    }
    function toString() {
        trace("toString() called");
        return this.color.toString();
    }
    function valueOf() {
        trace("valueOf() called");
        return this.color;
    }
}
