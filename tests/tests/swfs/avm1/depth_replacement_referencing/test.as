function setMc(m) {
   _root.createEmptyMovieClip("child",1);
   mc = m;
}
var og_mc = _root.createEmptyMovieClip("child",1);
var mc = og_mc;
setMc(og_mc);
trace(mc);
