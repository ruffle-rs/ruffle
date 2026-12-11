// Sets FileReference.postData to values of different types, including
// empty strings and null, and traces the type and value it then has.

function show(name, file) {
    trace(name + ": " + typeof file.postData + " [" + file.postData + "]");
}

var file = new flash.net.FileReference();
show("new", file);

file.postData = "a=1";
show("a=1", file);
file.postData = "";
show("empty string", file);
file.postData = null;
show("null", file);
file.postData = { toString: function() { return ""; } };
show("object converted to an empty string", file);
file.postData = new String("");
show("empty String object", file);
file.postData = " ";
show("space", file);

file.postData = 5;
show("5", file);
file.postData = true;
show("true", file);
file.postData = { toString: function() { return "b=2"; } };
show("object converted to b=2", file);
file.postData = undefined;
show("undefined", file);

var emptyFile = new flash.net.FileReference();
emptyFile.postData = "";
show("new, then empty string", emptyFile);

var nullFile = new flash.net.FileReference();
nullFile.postData = null;
show("new, then null", nullFile);
