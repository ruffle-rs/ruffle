#!/usr/bin/env python3
"""Generate the Arabic joining and presentation-form tables for
`core/src/font/arabic_shaping.rs`.

Reads two files from the Unicode Character Database:

  * ArabicShaping.txt - the joining type of each Arabic letter.
  * UnicodeData.txt   - the presentation forms, which carry a compatibility
                        decomposition of the form `<isolated> 0628` naming the
                        letter and the position.

Usage:

    python3 tools/arabic-shaping-tables/generate.py ArabicShaping.txt UnicodeData.txt

The output is the two `const` tables, ready to paste into the module. Both are
sorted by code point, because the module looks them up with `binary_search`.
"""

import re
import sys

# The module only shapes text it considers right-to-left; these are the Arabic
# ranges it covers. See `is_rtl_letter`.
RANGES = ((0x0600, 0x06FF), (0x0750, 0x077F))

POSITIONS = ("isolated", "final", "initial", "medial")


def in_ranges(cp):
    return any(lo <= cp <= hi for lo, hi in RANGES)


def read_joining(path):
    joining = {}
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        fields = [f.strip() for f in line.split(";")]
        if len(fields) < 4:
            continue
        joining[int(fields[0], 16)] = fields[2]
    return joining


def read_forms(path):
    forms = {}
    for line in open(path, encoding="utf-8"):
        fields = line.split(";")
        if len(fields) < 6:
            continue
        # Only single-character decompositions name a form of one letter. A
        # two-character one is a ligature (lam-alef, or one of the FDFA
        # blessings), which this module handles separately.
        match = re.match(
            r"<(isolated|final|initial|medial)>\s+([0-9A-F]{4,6})$", fields[5]
        )
        if match:
            forms.setdefault(int(match.group(2), 16), {})[match.group(1)] = int(
                fields[0], 16
            )
    return forms


def read_marks(path):
    marks = []
    for line in open(path, encoding="utf-8"):
        fields = line.split(";")
        if len(fields) < 3:
            continue
        cp = int(fields[0], 16)
        if fields[2] == "Mn" and in_ranges(cp):
            marks.append(cp)
    return marks


def ranges(values):
    """Collapse a sorted list of code points into (first, last) runs."""
    out = []
    for cp in sorted(values):
        if out and cp == out[-1][1] + 1:
            out[-1] = (out[-1][0], cp)
        else:
            out.append((cp, cp))
    return out


def main(joining_path, forms_path):
    joining = read_joining(joining_path)
    forms = read_forms(forms_path)

    joining_rows = sorted(
        (cp, t) for cp, t in joining.items() if in_ranges(cp) and t in ("D", "R", "C")
    )
    # A letter with a presentation form but no joining type (U+0621 ARABIC LETTER
    # HAMZA) never reaches form selection, so it is left out.
    form_rows = sorted(
        (cp, forms[cp])
        for cp in forms
        if in_ranges(cp) and joining.get(cp) in ("D", "R", "C")
    )

    # The module treats a join-causing letter (tatweel) as dual-joining and draws
    # no form for it, so the table carries only the two kinds it acts on.
    print("const JOINING: &[(u32, Join)] = &[")
    for cp, t in joining_rows:
        kind = "Join::Dual" if t in ("D", "C") else "Join::Right"
        note = " // join-causing" if t == "C" else ""
        print(f"    (0x{cp:04X}, {kind}),{note}")
    print("];")
    print()

    print("const FORMS: &[(u32, [Option<u32>; 4])] = &[")
    for cp, positions in form_rows:
        cells = ", ".join(
            f"Some(0x{positions[p]:04X})" if p in positions else "None"
            for p in POSITIONS
        )
        print(f"    (0x{cp:04X}, [{cells}]),")
    print("];")
    print()

    print("// is_mark ranges (general category Mn):")
    print("    " + " | ".join(
        f"0x{lo:04X}..=0x{hi:04X}" if lo != hi else f"0x{lo:04X}"
        for lo, hi in ranges(read_marks(forms_path))
    ))

    missing = [cp for cp, _ in form_rows if cp not in dict(joining_rows)]
    assert not missing, missing
    print()
    print(f"// {len(joining_rows)} joining letters, {len(form_rows)} with forms")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
