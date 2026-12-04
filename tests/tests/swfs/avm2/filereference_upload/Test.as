package {
  import flash.display.Sprite;
  public class Test extends Sprite { }
}

import flash.events.DataEvent;
import flash.events.Event;
import flash.events.HTTPStatusEvent;
import flash.events.IOErrorEvent;
import flash.net.FileFilter;
import flash.net.FileReference;
import flash.net.URLRequest;
import flash.net.URLRequestMethod;
import flash.net.URLVariables;
import flash.utils.setTimeout;

var file = new FileReference();

// Each upload starts a while after the one before it, by when that one has
// finished.
var uploads = [
    function() {
        trace("// upload: GET, whose URLVariables go in the URL, and a field name");
        var vars = new URLVariables();
        vars.s = "1.a-b c";
        var request = new URLRequest("upload_response.xml");
        request.method = URLRequestMethod.GET;
        request.data = vars;
        file.upload(request, "upfile");
    },
    function() {
        trace("// upload: GET to a URL with a query");
        var vars = new URLVariables();
        vars.s = "2";
        var request = new URLRequest("upload_response.xml?q=1");
        request.data = vars;
        file.upload(request);
    },
    function() {
        trace("// upload: GET with string data");
        var request = new URLRequest("upload_response.xml");
        request.data = "a=1&b=two%20words+x&c";
        file.upload(request);
    },
    function() {
        trace("// upload: empty response");
        var request = new URLRequest("upload.php?debug-success-empty");
        request.method = URLRequestMethod.POST;
        file.upload(request);
    },
    function() {
        trace("// upload: HTTP error");
        file.upload(new URLRequest("upload.php?debug-error-statuscode=404"));
    },
    function() {
        trace("// upload: POST with URLVariables");
        var vars = new URLVariables();
        vars.type = "background-image";
        var request = new URLRequest("upload_response.xml");
        request.method = URLRequestMethod.POST;
        request.data = vars;
        file.upload(request);
    },
    function() {
        trace("// upload: POST with string data");
        var request = new URLRequest("upload_response.xml");
        request.method = URLRequestMethod.POST;
        request.data = "a=1&b=two%20words+x&c";
        file.upload(request);
    }
];

// Flash Player stalls if the next upload starts inside an event of the one
// before it, so uploads start from a timer.
function startNext() {
    if (uploads.length > 0) {
        uploads.shift()();
        setTimeout(startNext, 500);
    } else {
        trace("// done");
    }
}

function onEvent(e) {
    if (e is DataEvent) {
        trace(e.type + ": " + e.data);
    } else if (e is HTTPStatusEvent) {
        trace(e.type + ": " + e.status);
    } else if (e is IOErrorEvent) {
        // Flash Player adds the absolute URL to the text.
        trace(e.type + " " + e.errorID);
    } else {
        trace(e.type);
    }
}

// Flash Player sends progress events while it sends the file, which a file
// this small usually skips, so they aren't traced.
for each (var type in [Event.OPEN, Event.COMPLETE,
        DataEvent.UPLOAD_COMPLETE_DATA, HTTPStatusEvent.HTTP_STATUS, IOErrorEvent.IO_ERROR]) {
    file.addEventListener(type, onEvent);
}

trace("// upload before browse");
try {
    file.upload(new URLRequest("upload_response.xml"));
} catch (e) {
    trace(e);
}

file.addEventListener(Event.SELECT, function(e) {
    trace("select: " + file.name + ", " + file.size + " bytes");
    setTimeout(startNext, 0);
});
file.browse([new FileFilter("debug-select-success", "*.txt")]);
