# Running the test

To verify the requests sent over the network, run `server.py` from this directory. It serves the files in `localhost` and saves every request it receives to `requests/`. Then, run `http://localhost:8000/test.swf` in either Flash Player or the Ruffle Desktop player. Loading the SWF from the server lets it send requests there without a trust file.

Click the stage to start the downloads, cancel the first save dialog, and save the second file anywhere.

Both players should only send a request for the second download.
