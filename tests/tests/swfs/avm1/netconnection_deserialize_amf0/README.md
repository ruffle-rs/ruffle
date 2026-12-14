# NetConnection AMF0 deserialization tests

This directory groups the AVM1 NetConnection AMF0 deserialization tests.
Each child directory is an independent filesystem test with its own
`test.toml`, SWF, expected output, and `localhost` response fixtures.

## Running the tests in Flash Player

Run the shared fixture server from this directory, passing the child test
directory name. For example:

```sh
python3 server.py constructor_probe
```

Then open `constructor_probe/test.swf` in Flash Player. Use the matching
child directory name for the other tests:

- `array_constructor_unavailable`
- `constructor_probe`
- `date_constructor_throws`
- `date_xml_edge_cases`
- `ecma_array_length`
- `malformed_xml`
- `unsupported_value`

The server reads the response from that child's `localhost` directory.
Only run one server at a time because each instance listens on port 8000.

Flash Player must be permitted to make network requests. On Linux, add an
ancestor directory of these SWFs to
`/etc/adobe/FlashPlayerTrust/test.cfg`, for example:

```
/path/to/ruffle/tests/tests/swfs/avm1
```

The Date fixtures include timezone information. Use UTC as the system or
Flash Player timezone when comparing their output.
