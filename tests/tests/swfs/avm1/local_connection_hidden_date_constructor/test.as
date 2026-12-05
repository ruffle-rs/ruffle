var OriginalDate = Date;
var receiver = new LocalConnection();
var sender = new LocalConnection();

receiver.got = function(d) {
    trace(OriginalDate.prototype.getTime.call(d));
};
receiver.connect("hidden_date");

ASSetPropFlags(_global, "Date", 0x4000);
sender.send("hidden_date", "got", new OriginalDate(100));
