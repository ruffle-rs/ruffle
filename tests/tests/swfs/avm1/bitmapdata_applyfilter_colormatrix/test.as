import flash.display.BitmapData;
import flash.filters.ColorMatrixFilter;
import flash.geom.Point;

var bmd:BitmapData = new BitmapData(150, 150, true, 0xAABBCCFF);

var mc:MovieClip = this.createEmptyMovieClip("mc", this.getNextHighestDepth());
mc.attachBitmap(bmd, this.getNextHighestDepth());

var filter:ColorMatrixFilter = new ColorMatrixFilter([
    0, 1, 0, 0, 0,
    0, 0, 1, 0, 0,
    0, 0, 0, 1, 0,
    1, 0, 0, 0, 0
]);

bmd.applyFilter(bmd, bmd.rectangle, new Point(0, 0), filter);
