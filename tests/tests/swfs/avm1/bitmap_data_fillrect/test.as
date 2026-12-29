import flash.display.BitmapData;

function test() {
    testFill({x: 0, y: 0, width: 0, height: 0});
    testFill({x: 0, y: 0, width: 5, height: 5});
    testFill({x: -5, y: -5, width: 8, height: 8});
    testFill({x: 15, y: 15, width: -8, height: -8});
    testFill(new Rectangle(0, 0, 10, 10));
    testFill({x: -10, y: -10, width: 100, height: 100});
    testFill({x: 0, y: 0, width: 0, height: 0});
}

function testFill(rect) {
    testFillOpaque(rect);
    testFillTransparent(rect);
}

function testFillOpaque(rect) {
    var bmd = new BitmapData(10, 10, false, 0x000000BB);
    bmd.fillRect(rect, 0x00FF0000);
    addBitmap(bmd);
}

function testFillTransparent(rect) {
    var bmd = new BitmapData(10, 10, true, 0x440000BB);
    bmd.fillRect(rect, 0xAAFF0000);
    addBitmap(bmd);
}

function addBitmap(bmd) {
    var i = numTests++;
    var x = Math.floor(i % 10);
    var y = Math.floor(i / 10);
    var mc = this.createEmptyMovieClip("test", this.getNextHighestDepth());
    mc.attachBitmap(bmd, this.getNextHighestDepth());
    mc._x = 20 + (x * 20);
    mc._y = 20 + (y * 20);
}

var numTests = 0;
test();
