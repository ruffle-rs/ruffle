class TestStringColor {
    var color:String;
    function TestStringColor(c:String) {
        this.color = c;
    }
    function toString() {
        trace("toString() called");
        return this.color;
    }
}
