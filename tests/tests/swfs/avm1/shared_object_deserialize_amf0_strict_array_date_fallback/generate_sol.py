#!/usr/bin/env python3
"""Generate the StrictArray SharedObject fixture from the detection fixture.

Flash saves ActionScript Arrays in SharedObjects as AMF0 ECMAArrays, even
when their indexes are dense. This converts the dates ECMAArray in the
sibling detection test's SOL into a StrictArray for the fallback test.

Place this script in shared_object_deserialize_amf0_strict_array_date_fallback
and run python3 generate_sol.py. No third-party packages are required.
"""

import argparse
import struct
import sys
from pathlib import Path

SOURCE = (
    Path(__file__).resolve().parent.parent
    / "shared_object_deserialize_amf0_strict_array_date_detection"
    / "AMF0StrictArrayDate.sol"
)
OUTPUT = Path(__file__).resolve().parent / "AMF0StrictArrayDate.sol"


def read_uint(data: bytes, offset: int, size: int, field: str) -> tuple[int, int]:
    if offset + size > len(data):
        raise ValueError(f"truncated SOL while reading {field}")
    return int.from_bytes(data[offset : offset + size], "big"), offset + size


def skip_value(data: bytes, offset: int) -> int:
    """Skip the scalar AMF0 value of a root property before dates."""
    if offset >= len(data):
        raise ValueError("truncated AMF0 value")

    marker = data[offset]
    cursor = offset + 1
    if marker == 0x00:  # Number
        size = 8
    elif marker == 0x01:  # Boolean
        size = 1
    elif marker == 0x02:  # Short String
        length, cursor = read_uint(data, cursor, 2, "string length")
        size = length
    elif marker in (0x05, 0x06):  # Null or Undefined
        size = 0
    elif marker == 0x0B:  # Date
        size = 10
    else:
        raise ValueError(f"unsupported AMF0 value before dates: marker 0x{marker:02x}")

    if cursor + size > len(data):
        raise ValueError("truncated AMF0 property value")
    return cursor + size


def convert(source: bytes) -> bytes:
    """Replace the root dates ECMAArray with an equivalent StrictArray."""
    if len(source) < 12 or source[:2] != b"\x00\xbf":
        raise ValueError("not a Flash SOL file (expected 00 BF header)")
    if struct.unpack(">I", source[2:6])[0] != len(source) - 6:
        raise ValueError("SOL header length does not match file size")
    if source[6:10] != b"TCSO":
        raise ValueError("unexpected SOL signature (expected TCSO)")

    # TCSO header: version, four reserved bytes, name length/name, three
    # reserved bytes, then root properties (whose names have 24-bit lengths).
    version, cursor = read_uint(source, 10, 2, "SOL version")
    if version != 4:
        raise ValueError(f"unsupported SOL version: {version}")
    cursor += 4
    name_length, cursor = read_uint(source, cursor, 2, "SharedObject name length")
    if cursor + name_length > len(source):
        raise ValueError("truncated SharedObject name")
    if source[cursor : cursor + name_length] != b"AMF0StrictArrayDate":
        raise ValueError("unexpected SharedObject name")
    cursor += name_length + 3

    # Find the root property, skipping earlier scalar values such as saved.
    while cursor < len(source):
        name_length, cursor = read_uint(source, cursor, 3, "property name length")
        if name_length == 0:
            break
        if cursor + name_length > len(source):
            raise ValueError("truncated SharedObject property name")
        name = source[cursor : cursor + name_length]
        cursor += name_length
        if name == b"dates":
            break
        cursor = skip_value(source, cursor)
    else:
        raise ValueError("SharedObject property 'dates' not found")

    array_offset = cursor
    if cursor >= len(source) or source[cursor] != 0x08:
        marker = source[cursor] if cursor < len(source) else None
        raise ValueError(f"dates is not an AMF0 ECMAArray (marker: {marker!r})")

    count, cursor = read_uint(source, cursor + 1, 4, "ECMAArray count")
    values = bytearray()
    for index in range(count):
        key_length, cursor = read_uint(source, cursor, 2, "ECMAArray key length")
        if cursor + key_length > len(source):
            raise ValueError("truncated ECMAArray key")
        key = source[cursor : cursor + key_length]
        cursor += key_length
        if key != str(index).encode("ascii"):
            raise ValueError(f"expected dense ECMAArray key {index}, got {key!r}")
        if cursor >= len(source) or source[cursor] != 0x0B:
            raise ValueError(f"ECMAArray element {index} is not an AMF0 Date")
        value_end = skip_value(source, cursor)
        values.extend(source[cursor:value_end])
        cursor = value_end

    # ECMAArray entries end with 00 00 09; StrictArray entries do not.
    if source[cursor : cursor + 3] != b"\x00\x00\x09":
        raise ValueError("ECMAArray is missing its 00 00 09 terminator")
    array_end = cursor + 3

    strict_array = b"\x0a" + struct.pack(">I", count) + values
    result = bytearray(source[:array_offset] + strict_array + source[array_end:])
    struct.pack_into(">I", result, 2, len(result) - 6)
    return bytes(result)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", nargs="?", type=Path, default=SOURCE)
    parser.add_argument("-o", "--output", type=Path, default=OUTPUT)
    args = parser.parse_args()

    try:
        result = convert(args.source.read_bytes())
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_bytes(result)
    except (OSError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1

    print(f"Generated {args.output} from {args.source} ({len(result)} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
