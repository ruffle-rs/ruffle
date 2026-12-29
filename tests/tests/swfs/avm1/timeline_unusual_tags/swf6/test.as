// Functions used by the frames in test.swfasm. They trace the characters on the
// timeline: found using enumeration, and found at every used depth.

// Make methods available in SWF versions that hide them
ASSetPropFlags(MovieClip.prototype, "getInstanceAtDepth", 0, 1408);

function describe(clip, indent) {
	for (var depth = -16384; depth <= -16376; depth++) {
		describeDepth(clip, depth, indent);
	}
	describeDepth(clip, 49151, indent);
}

function describeDepth(clip, depth, indent) {
	var child = clip.getInstanceAtDepth(depth);
	if (child == undefined) {
		return;
	}
	if (child == clip) {
		trace(indent + depth + ": not a clip");
		return;
	}
	var color = new Color(child).getTransform();
	trace(indent + depth + ": " + typeof child + " " + child + ", name: " + child._name
		+ ", position: " + child._x + ", " + child._y
		+ ", size: " + child._width + ", " + child._height
		+ ", frames: " + child._currentframe + "/" + child._totalframes
		+ ", color: " + color.ra + ", " + color.gb);
	if (indent.length < 4 && typeof child == "movieclip") {
		describe(child, indent + "  ");
	}
}

function dump(name) {
	trace("// " + name);
	trace("frame: " + _root._currentframe + ", size: " + _root._width + ", " + _root._height);
	var names = [];
	for (var property in _root) {
		if (typeof _root[property] == "movieclip" || typeof _root[property] == "object") {
			names.push(property);
		}
	}
	trace("properties: " + names);
	describe(_root, "  ");
	if (_root._currentframe == _root._totalframes) {
		_root.stop();
	}
}
