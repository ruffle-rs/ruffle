// Passes a clip reference as the filter array of FileReference.browse
// and FileReferenceList.browse. The clip has array-like `length` and
// `0` properties holding a valid filter. A plain object with the same
// properties is the control.

var filter = new Object();
filter.description = "txt";
filter.extension = "*.txt";

var clip = _root.createEmptyMovieClip("clip", _root.getNextHighestDepth());
clip.length = 1;
clip[0] = filter;

var fileRef = new flash.net.FileReference();

trace("// clip reference as filter array");
trace(fileRef.browse(clip));

trace("// clip reference as FileReferenceList filter array");
trace(new flash.net.FileReferenceList().browse(clip));

var arrayLike = new Object();
arrayLike.length = 1;
arrayLike[0] = filter;

trace("// plain object with the same properties");
trace(fileRef.browse(arrayLike));

trace("Done");
