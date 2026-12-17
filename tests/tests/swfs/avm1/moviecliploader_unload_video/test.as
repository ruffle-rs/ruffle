stop();

var videoRef = the_video;
var probeCalls = 0;

videoRef.probeAfterUnload = function() {
    probeCalls++;
};

var loader = new MovieClipLoader();

trace("video target exists: " + (videoRef != undefined));
trace("unloadClip returned: " + loader.unloadClip(videoRef));

// The native display object should now be marked as removed.
// An ordinary method invocation should no longer execute.
videoRef.probeAfterUnload();

trace("probe calls after unload: " + probeCalls);
