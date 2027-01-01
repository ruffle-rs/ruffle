function keys(obj) {
    var result = [];
    for (var key in obj) {
        result.push(key);
    }

    return result.join(",");
}

function testFileReference() {
    trace("// FileReference");
    var fr = new flash.net.FileReference();
    trace("keys: " + keys(fr));
    trace("own name: " + fr.hasOwnProperty("name"));
    trace("prototype name: " + flash.net.FileReference.prototype.hasOwnProperty("name"));

    fr.name = "changed";
    trace("name after set: " + fr.name);

    trace("delete name: " + delete fr.name);
    trace("own name after delete: " + fr.hasOwnProperty("name"));
    trace("");
}

function testFileReferenceList() {
    trace("// FileReferenceList");
    var frl = new flash.net.FileReferenceList();
    trace("keys: " + keys(frl));
    trace("fileList: " + typeof frl.fileList + " [" + frl.fileList + "]");
    trace("fileList is an Array: " + (frl.fileList instanceof Array));
    trace("own fileList: " + frl.hasOwnProperty("fileList"));
    trace("prototype fileList: " + flash.net.FileReferenceList.prototype.hasOwnProperty("fileList"));

    var other = new flash.net.FileReferenceList();
    trace("fileList shared with another list: " + (frl.fileList == other.fileList));

    trace("delete fileList: " + delete frl.fileList);
    trace("own fileList after delete: " + frl.hasOwnProperty("fileList"));
    trace("");
}

testFileReference();
testFileReferenceList();
trace("// Done");
