// Uses features which depend on the SWF version, in a SWF that is newer than
// the newest version supported by the player. Cases are labeled with the SWF
// version they depend on.

trace("getSWFVersion: " + this.getSWFVersion());

var number = -1;
trace("SWF 10, unsigned shift: " + (number >>> 0));

var bitmap = new flash.display.BitmapData(3000, 1);
trace("SWF 10, width of a wide bitmap: " + bitmap.width);

bitmap = new flash.display.BitmapData(9000, 1);
trace("SWF 13, width of a very wide bitmap: " + bitmap.width);

this.createTextField("field", 1, 0, 0, 100, 100);
field.html = true;
field.htmlText = "<font size='200'>text</font>";
trace("SWF 13, large font size: " + field.getTextFormat(0, 1).size);
