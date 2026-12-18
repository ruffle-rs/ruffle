The expected output was recorded with the Linux Flash Player 32 debugger
on Xvfb, as the test runner can't send mouse input to Flash Player. The
events in `input.json` were sent with xdotool (`mousemove` to the stage
coordinates, `mousedown 1`, `mouseup 1`), about 0.3 seconds apart, and the
trace log was copied without changes. Each recording was made twice, with
identical output.

In Ruffle, the events are one tick apart (`Wait`).
