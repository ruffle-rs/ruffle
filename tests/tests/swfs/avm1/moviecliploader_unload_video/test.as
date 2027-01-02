stop();

var videoRef = the_video;
var probeCalls = 0;

videoRef.probeAfterUnload = function() {
    probeCalls++;
};

var loader = new MovieClipLoader();

trace("video target exists: " + (videoRef != undefined));
trace("unloadClip returned: " + loader.unloadClip(videoRef));

// unloadClip does not remove a Video object, so its script methods remain callable.
videoRef.probeAfterUnload();

trace("probe calls after unload: " + probeCalls);
