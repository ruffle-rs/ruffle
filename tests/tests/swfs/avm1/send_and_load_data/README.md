# Running the test

To verify the actual requests sent over the network, run `server.py` from this directory.
It answers like the test runner's fake responses do and saves every request it receives to `requests/`.
Then, run `http://localhost:8000/test.swf` in either Flash Player or the Ruffle Desktop player.
Loading the SWF from the server lets it send requests there without a trust file.

The request lines, `Content-Type` headers and bodies saved for both players should match.
The `Navigator::fetch` entries in `output.txt` come from the test runner, not from Flash Player.
