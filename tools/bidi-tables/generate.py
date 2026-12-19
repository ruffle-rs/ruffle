#!/usr/bin/env python3
"""Generate the bidi bracket and mirroring tables for
`core/src/font/arabic_shaping.rs`.

Reads two files from the Unicode Character Database:

  * BidiBrackets.txt  - the Bidi_Paired_Bracket property: for each bracket, the
                        character it pairs with and whether it opens or closes.
  * BidiMirroring.txt - the Bidi_Mirroring_Glyph property: the character to draw
                        instead when the resolved level is odd.

Usage:

    python3 tools/bidi-tables/generate.py BidiBrackets.txt BidiMirroring.txt

The output is the two `const` tables, ready to paste into the module. Both are
sorted by code point, because the module looks them up with `binary_search`.
"""

import sys


def read_brackets(path):
    pairs = []
    for line in open(path, encoding="utf-8"):
        line = line.split("#")[0].strip()
        if not line:
            continue
        code, paired, kind = (field.strip() for field in line.split(";"))
        if kind not in ("o", "c"):
            continue
        pairs.append((int(code, 16), int(paired, 16), kind == "o"))
    return sorted(pairs)


def read_mirroring(path):
    mirroring = []
    for line in open(path, encoding="utf-8"):
        line = line.split("#")[0].strip()
        if not line:
            continue
        code, mirrored = (field.strip() for field in line.split(";"))
        mirroring.append((int(code, 16), int(mirrored, 16)))
    return sorted(mirroring)


def main(brackets_path, mirroring_path):
    brackets = read_brackets(brackets_path)
    mirroring = read_mirroring(mirroring_path)

    print("const BRACKETS: &[(u32, u32, bool)] = &[")
    for code, paired, is_open in brackets:
        print(f"    (0x{code:04X}, 0x{paired:04X}, {str(is_open).lower()}),")
    print("];")
    print()

    print("const MIRRORING: &[(u32, u32)] = &[")
    for code, mirrored in mirroring:
        print(f"    (0x{code:04X}, 0x{mirrored:04X}),")
    print("];")
    print()

    # Every pair must be mirrored, in both directions: that is what makes a pair
    # of brackets come out the right way round when the run is right-to-left.
    mirrored = dict(mirroring)
    for code, paired, _ in brackets:
        assert mirrored.get(code) == paired, (hex(code), hex(paired))
        assert mirrored.get(paired) == code, (hex(paired), hex(code))

    # Mirrors come in pairs, so mirroring twice returns the original.
    for code, target in mirroring:
        assert mirrored.get(target) == code, (hex(code), hex(target))

    print(f"// {len(brackets)} bracket characters ({len(brackets) // 2} pairs), "
          f"{len(mirroring)} mirroring entries")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
