// Sends FSCommands to the page. The page's handler throws on "throw",
// which must not stop this script.
trace("Loaded!");
fscommand("throw", "");
fscommand("command", "some args");
fscommand("no_args");
trace("Done!");
stop();
