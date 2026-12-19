#!/usr/bin/env python3
"""Writes test.swfasm, cases.as and frame2.as for avm1/goto_rewind_script_depths.

Usage (from this directory): python3 -I generate.py

The case table below is the only place where the cases are defined. Each
case gets its own depth, BASE + 10 * case, inside two copies of the test
clip: timelineDepths (BASE = -16000) and scriptDepths (BASE = 100).
"""

from dataclasses import dataclass, field
from pathlib import Path

HERE = Path(__file__).resolve().parent

# The nested clip of case N has the sprite id of its test clip + N, and
# the rewind clip has the sprite id of its test clip + REWIND_CLIP_ID_OFFSET.
TEST_CLIPS = [
    # (test clip name, sprite id, BASE)
    ("timelineDepths", 100, -16000),
    ("scriptDepths", 200, 100),
]

# Characters defined by the fixed tags below.
A, B = 1, 2  # empty sprites; A is exported as "expA"
E1, E2 = 5, 6  # edit texts "e1" and "e2"
S1, S2 = 7, 8  # boxes at y 0 and y 40
TA, TB = 10, 11  # static texts "a" and "b"


@dataclass
class Place:
    character: int
    name: str | None = None
    ratio: int | None = None
    at: tuple[int, int] | None = None
    plus_five: bool = False  # placed at depth + 5


@dataclass
class Move:
    character: int | None = None
    at: tuple[int, int] | None = None
    ratio: int | None = None


class Remove:
    pass


@dataclass
class Case:
    number: int
    description: str
    frames: dict
    script: list[str] = field(default_factory=list)
    marked: bool = False
    traces_plus_five: bool = False  # the scripts also trace depth + 5


# Cases 1-45 are placed in the test clip itself. "{depth}" in a frame-2
# script line is replaced with the case's depth.
TIMELINE_CASES = [
    Case(1, "f1 A; f2 remove+B",
         {1: [Place(A, "c1a")], 2: [Remove(), Place(B, "c1b")]}),
    Case(2, "f1 A (marked), persists",
         {1: [Place(A, "c2a")]}, marked=True),
    Case(3, "f1 A; f2 remove+B, script B._x = 5",
         {1: [Place(A, "c3a")], 2: [Remove(), Place(B, "c3b")]},
         ["c3b._x = 5;"]),
    Case(4, "f1 A; f2 remove+B, script B._alpha = 50",
         {1: [Place(A, "c4a")], 2: [Remove(), Place(B, "c4b")]},
         ["c4b._alpha = 50;"]),
    Case(5, "f1 A; f2 remove+B, script sets a variable on B",
         {1: [Place(A, "c5a")], 2: [Remove(), Place(B, "c5b")]},
         ["c5b.customVar = 1;"]),
    Case(6, "f1 A at depth, B at depth+5; f2 script B.swapDepths(depth)",
         {1: [Place(A, "c6a"), Place(B, "c6b", plus_five=True)]},
         ["c6b.swapDepths({depth});"], traces_plus_five=True),
    Case(7, "f1 A (marked); f2 script A.swapDepths(depth+5)",
         {1: [Place(A, "c7a")]},
         ["c7a.swapDepths({depth} + 5);"], marked=True, traces_plus_five=True),
    Case(8, "f1 nothing; f2 B",
         {2: [Place(B, "c8b")]}),
    Case(9, "f1 A (marked); f2 PlaceObject move (matrix)",
         {1: [Place(A, "c9a")], 2: [Move(at=(7, 3))]}, marked=True),
    Case(10, "f1 A (marked); f2 PlaceObject move (matrix, character B)",
         {1: [Place(A, "c10a")], 2: [Move(B, at=(7, 3))]}, marked=True),
    Case(11, "f1 A (marked); f2 remove+A",
         {1: [Place(A, "c11a")], 2: [Remove(), Place(A, "c11x")]}, marked=True),
    Case(12, "f1 A (marked); f2 remove",
         {1: [Place(A, "c12a")], 2: [Remove()]}, marked=True),
    Case(13, "f1 A; f2 script A.removeMovieClip(), case 8's B duplicated to depth",
         {1: [Place(A, "c13a")]},
         ["c13a.removeMovieClip();", 'c8b.duplicateMovieClip("c13d", {depth});']),
    Case(14, "f1 A; f2 remove; f3 B",
         {1: [Place(A, "c14a")], 2: [Remove()], 3: [Place(B, "c14b")]}),
    Case(15, "f1 A; f2 remove+B; f3 PlaceObject move B (matrix)",
         {1: [Place(A, "c15a")], 2: [Remove(), Place(B, "c15b")], 3: [Move(at=(7, 3))]}),
    Case(16, "f1 B (marked); f2 PlaceObject move (matrix, character A)",
         {1: [Place(B, "c16b")], 2: [Move(A, at=(7, 3))]}, marked=True),
    Case(17, "f1 A r1; f2 remove+B r2",
         {1: [Place(A, "c17a", 1)], 2: [Remove(), Place(B, "c17b", 2)]}),
    Case(18, "f1 A r1 (marked); f2 remove+A r2",
         {1: [Place(A, "c18a", 1)], 2: [Remove(), Place(A, "c18x", 2)]}, marked=True),
    Case(19, "f1 A r1; f2 remove+B r1",
         {1: [Place(A, "c19a", 1)], 2: [Remove(), Place(B, "c19b", 1)]}),
    Case(20, "f1 A r1 (marked), persists",
         {1: [Place(A, "c20a", 1)]}, marked=True),
    Case(21, "f1 A r1; f2 remove+B r2, script B._x = 5",
         {1: [Place(A, "c21a", 1)], 2: [Remove(), Place(B, "c21b", 2)]},
         ["c21b._x = 5;"]),
    Case(22, "f1 A r1; f2 remove+B r2, script sets a variable on B",
         {1: [Place(A, "c22a", 1)], 2: [Remove(), Place(B, "c22b", 2)]},
         ["c22b.customVar = 1;"]),
    Case(23, "f1 A r1; f2 remove+B r2, script B._alpha = 50",
         {1: [Place(A, "c23a", 1)], 2: [Remove(), Place(B, "c23b", 2)]},
         ["c23b._alpha = 50;"]),
    Case(24, "f1 A r1; f2 B r2 at depth+5, script B.swapDepths(depth)",
         {1: [Place(A, "c24a", 1)], 2: [Place(B, "c24b", 2, plus_five=True)]},
         ["c24b.swapDepths({depth});"], traces_plus_five=True),
    Case(25, "f1 A r1 (marked); f2 PlaceObject move (ratio 5)",
         {1: [Place(A, "c25a", 1)], 2: [Move(ratio=5)]}, marked=True),
    Case(26, "f1 A r1; f2 remove+B r2, script B.swapDepths(depth+5), then back",
         {1: [Place(A, "c26a", 1)], 2: [Remove(), Place(B, "c26b", 2)]},
         ["c26b.swapDepths({depth} + 5);", "c26b.swapDepths({depth});"], traces_plus_five=True),
    Case(27, "f1 A r1; f2 remove+B r2, script B.removeMovieClip()",
         {1: [Place(A, "c27a", 1)], 2: [Remove(), Place(B, "c27b", 2)]},
         ["c27b.removeMovieClip();"]),
    Case(28, "f1 A r1 (marked); f2 script A duplicated to depth+5",
         {1: [Place(A, "c28a", 1)]},
         ['c28a.duplicateMovieClip("c28d", {depth} + 5);'], marked=True, traces_plus_five=True),
    Case(29, "f1 A r1 (marked); f2 script A.swapDepths(depth+5)",
         {1: [Place(A, "c29a", 1)]},
         ["c29a.swapDepths({depth} + 5);"], marked=True, traces_plus_five=True),
    Case(30, "f1 A r1 (marked); f2 B r2 at depth+5, script A.swapDepths(depth+5)",
         {1: [Place(A, "c30a", 1)], 2: [Place(B, "c30b", 2, plus_five=True)]},
         ["c30a.swapDepths({depth} + 5);"], marked=True, traces_plus_five=True),
    Case(31, "f1 A (no ratio); f2 remove+B r2",
         {1: [Place(A, "c31a")], 2: [Remove(), Place(B, "c31b", 2)]}),
    Case(32, "f1 A r0; f2 remove+B r2",
         {1: [Place(A, "c32a", 0)], 2: [Remove(), Place(B, "c32b", 2)]}),
    Case(33, "f1 A r1; f2 remove+B (no ratio)",
         {1: [Place(A, "c33a", 1)], 2: [Remove(), Place(B, "c33b")]}),
    Case(34, "f1 A (no ratio); f2 remove+B r0",
         {1: [Place(A, "c34a")], 2: [Remove(), Place(B, "c34b", 0)]}),
    Case(35, "f1 A; f2 remove, script attachMovie(A) to depth",
         {1: [Place(A, "c35a")], 2: [Remove()]},
         ['attachMovie("expA", "c35s", {depth});']),
    Case(36, "f1 nothing; f2 script attachMovie(A) to depth",
         {},
         ['attachMovie("expA", "c36s", {depth});']),
    Case(37, "f1 A; f2 remove, script createEmptyMovieClip to depth",
         {1: [Place(A, "c37a")], 2: [Remove()]},
         ['createEmptyMovieClip("c37s", {depth});']),
    Case(38, "f1 nothing; f2 script createEmptyMovieClip to depth",
         {},
         ['createEmptyMovieClip("c38s", {depth});']),
    Case(39, "f1 A; f2 remove, script createTextField to depth",
         {1: [Place(A, "c39a")], 2: [Remove()]},
         ['createTextField("c39s", {depth}, 0, 0, 10, 10);']),
    Case(40, "f1 nothing; f2 script createTextField to depth",
         {},
         ['createTextField("c40s", {depth}, 0, 0, 10, 10);']),
    Case(41, "f1 E1 (marked); f2 remove+E1 (same placement)",
         {1: [Place(E1, "c41e", at=(0, 200))], 2: [Remove(), Place(E1, "c41e", at=(0, 200))]},
         marked=True),
    Case(42, "f1 E1 (marked); f2 remove+E1 (other matrix)",
         {1: [Place(E1, "c42e", at=(0, 200))], 2: [Remove(), Place(E1, "c42e", at=(7, 203))]},
         marked=True),
    Case(43, "f1 E1 (marked); f2 remove+E2 (same name and matrix)",
         {1: [Place(E1, "c43e", at=(0, 200))], 2: [Remove(), Place(E2, "c43e", at=(0, 200))]},
         marked=True),
    Case(44, "f1 E1 (marked); f2 PlaceObject move (matrix)",
         {1: [Place(E1, "c44e", at=(0, 200))], 2: [Move(at=(7, 3))]}, marked=True),
    Case(45, "f1 nothing; f2 E1",
         {2: [Place(E1, "c45e", at=(0, 200))]}),
]

# Cases 46-53 are each in their own 2-frame clip clipN, placed at the
# case's depth, which plays to frame 2, stops and is sent back to frame 1.
NESTED_CASES = [
    Case(46, "f1 S1; f2 remove+S1 (same placement)",
         {1: [Place(S1, at=(0, 0))], 2: [Remove(), Place(S1, at=(0, 0))]}),
    Case(47, "f1 S1; f2 remove+S1 (other matrix)",
         {1: [Place(S1, at=(0, 0))], 2: [Remove(), Place(S1, at=(0, 20))]}),
    Case(48, "f1 S1; f2 remove+S2 (same matrix)",
         {1: [Place(S1, at=(0, 0))], 2: [Remove(), Place(S2, at=(0, 0))]}),
    Case(49, "f1 nothing; f2 S1",
         {2: [Place(S1, at=(0, 0))]}),
    Case(50, "f1 TA; f2 remove+TA (same placement)",
         {1: [Place(TA, at=(0, 12))], 2: [Remove(), Place(TA, at=(0, 12))]}),
    Case(51, "f1 TA; f2 remove+TA (other matrix)",
         {1: [Place(TA, at=(0, 12))], 2: [Remove(), Place(TA, at=(0, 32))]}),
    Case(52, "f1 TA; f2 remove+TB (same matrix)",
         {1: [Place(TA, at=(0, 12))], 2: [Remove(), Place(TB, at=(0, 12))]}),
    Case(53, "f1 nothing; f2 TA",
         {2: [Place(TA, at=(0, 12))]}),
]

# Cases 54-56 are in the 4-frame clips toFrame3 and toFrame4, which go
# from frame 1 to frame 3 or 4 and then back to frame 2.
REWIND_CLIP_CASES = [
    Case(54, "f1 A; f2 remove; f3 A",
         {1: [Place(A, "c54a")], 2: [Remove()], 3: [Place(A, "c54c")]}),
    Case(55, "f1 A; f2 remove+B; f3 remove+A",
         {1: [Place(A, "c55a")], 2: [Remove(), Place(B, "c55b")],
          3: [Remove(), Place(A, "c55c")]}),
    Case(56, "f1 A r1; f2 remove+B r2; f3 remove+A r3",
         {1: [Place(A, "c56a", 1)], 2: [Remove(), Place(B, "c56b", 2)],
          3: [Remove(), Place(A, "c56c", 3)]}),
]

REWIND_CLIP_ID_OFFSET = 60

# The two rewind clips are placed at the depths of these unused case numbers.
REWIND_CLIPS = [("toFrame3", 57), ("toFrame4", 58)]

FIXED_DEFINITIONS = """\
        DefineSprite(id: 1, tags: [ShowFrame]),
        DefineSprite(id: 2, tags: [ShowFrame]),
        ExportAssets([(character: 1, name: "expA")]),
        Raw(code: 37, data: InlineBytes([ // DefineEditText E1
            "05 00", // id
            "60 00 3e 80 00 0c 80", // bounds: (0, 0) to (100, 20) px
            "80 00", // flags: HasText
            "00", // no variable
            "65 31 00", // text "e1"
        ])),
        Raw(code: 37, data: InlineBytes([ // DefineEditText E2
            "06 00", // id
            "60 00 3e 80 00 0c 80", // bounds: (0, 0) to (100, 20) px
            "80 00", // flags: HasText
            "00", // no variable
            "65 32 00", // text "e2"
        ])),
        DefineShape( // S1
            id: 7,
            bounds: (y: 0, width: 10, height: 10),
            shape: (
                fill_styles: [Solid("#000000")],
                records: [
                    StyleChange(move_to: (x: 0, y: 0), fill_style_1: 1),
                    StraightEdge(dx: 10),
                    StraightEdge(dy: 10),
                    StraightEdge(dx: -10),
                    StraightEdge(dy: -10),
                ],
            ),
        ),
        DefineShape( // S2
            id: 8,
            bounds: (y: 40, width: 10, height: 10),
            shape: (
                fill_styles: [Solid("#000000")],
                records: [
                    StyleChange(move_to: (x: 0, y: 40), fill_style_1: 1),
                    StraightEdge(dx: 10),
                    StraightEdge(dy: 10),
                    StraightEdge(dx: -10),
                    StraightEdge(dy: -10),
                ],
            ),
        ),
        DefineFont(id: 9, glyphs: [
            // Glyphs 0 and 1: em box above the baseline
            (records: [
                StyleChange(move_to: (x: 0, y: -51.2), fill_style_0: 1),
                StraightEdge(dx: 51.2),
                StraightEdge(dy: 51.2),
                StraightEdge(dx: -51.2),
                StraightEdge(dy: -51.2),
            ]),
            (records: [
                StyleChange(move_to: (x: 0, y: -51.2), fill_style_0: 1),
                StraightEdge(dx: 51.2),
                StraightEdge(dy: 51.2),
                StraightEdge(dx: -51.2),
                StraightEdge(dy: -51.2),
            ]),
        ]),
        Raw(code: 13, data: InlineBytes([ // DefineFontInfo
            "09 00", // font id
            "01 58", // name "X"
            "00", // flags
            "61 62", // codes: "a", "b"
        ])),
        Raw(code: 11, data: InlineBytes([ // DefineText TA
            "0a 00", // id
            "48 01 e1 10 00 00", // bounds: (0, -12) to (12, 0) px
            "00", // identity matrix
            "01 08", // glyph bits, advance bits
            "8c 09 00 00 00 00 f0 00", // font, black, 12 px
            "01 3c 00", // 1 glyph: 0, advance 6 px
            "00", // end
        ])),
        Raw(code: 11, data: InlineBytes([ // DefineText TB
            "0b 00", // id
            "50 00 f0 62 00 00", // bounds: (0, -12) to (24, 0) px
            "00", // identity matrix
            "01 08", // glyph bits, advance bits
            "8c 09 00 00 00 00 f0 00", // font, black, 12 px
            "01 bc 00", // 1 glyph: 1, advance 6 px
            "00", // end
        ])),
"""

GENERATED_BY = "Generated by generate.py from its case table; do not edit."

# PlaceObject depths in SWF tags are display depths plus 16384.
TAG_DEPTH_OFFSET = 16384


def depth_of(base, case_number):
    return base + 10 * case_number


def tag_for(operation, depth):
    tag_depth = depth + TAG_DEPTH_OFFSET

    if isinstance(operation, Remove):
        return f"RemoveObject2(depth: {tag_depth})"

    if isinstance(operation, Place):
        tag_depth += 5 if operation.plus_five else 0
        fields = [f"depth: {tag_depth}"]
    else:
        fields = [f"depth: {tag_depth}", "move: true"]

    if operation.character is not None:
        fields.append(f"character: {operation.character}")

    if operation.at is not None:
        x, y = operation.at
        fields.append(f"matrix: (translate_x: {x:.1f}, translate_y: {y:.1f})")

    if operation.ratio is not None:
        fields.append(f"ratio: {operation.ratio}")

    if isinstance(operation, Place) and operation.name is not None:
        fields.append(f'name: "{operation.name}"')

    return f"PlaceObject2({', '.join(fields)})"


def frame_tags(cases, frame, base):
    return [
        tag_for(operation, depth_of(base, case.number))
        for case in cases
        for operation in case.frames.get(frame, [])
    ]


def sprite(sprite_id, frames, frame_comments=False):
    lines = [f"        DefineSprite(id: {sprite_id}, tags: ["]

    for frame, tags in enumerate(frames, start=1):
        if frame_comments:
            lines.append(f"            // Frame {frame}")

        lines += [f"            {tag}," for tag in tags]
        lines.append("            ShowFrame,")

    lines.append("        ]),")

    return lines


def nested_case_sprite(case, sprite_id, base):
    frame_1 = frame_tags([case], 1, base)
    frame_2 = frame_tags([case], 2, base) + ['DoAction(Rascal(r#"stop();"#))']

    return sprite(sprite_id, [frame_1, frame_2])


def rewind_clip_sprite(sprite_id, base):
    frame_1 = frame_tags(REWIND_CLIP_CASES, 1, base) + ['DoAction(Rascal(r#"stop();"#))']
    frames = [frame_1] + [frame_tags(REWIND_CLIP_CASES, frame, base) for frame in (2, 3, 4)]

    return sprite(sprite_id, frames)


def test_clip_sprite(sprite_id, base):
    frame_1 = frame_tags(TIMELINE_CASES, 1, base)

    for case in NESTED_CASES:
        nested_clip = Place(sprite_id + case.number, f"clip{case.number}")
        frame_1.append(tag_for(nested_clip, depth_of(base, case.number)))

    for name, case_number in REWIND_CLIPS:
        rewind_clip = Place(sprite_id + REWIND_CLIP_ID_OFFSET, name)
        frame_1.append(tag_for(rewind_clip, depth_of(base, case_number)))

    frame_1 += [
        f'DoAction(Rascal(r#"var BASE = {base};"#))',
        'DoAction(Rascal(file: "cases.as"))',
        'DoAction(Rascal(file: "frame1.as"))',
    ]
    frame_2 = frame_tags(TIMELINE_CASES, 2, base) + ['DoAction(Rascal(file: "frame2.as"))']
    frame_3 = frame_tags(TIMELINE_CASES, 3, base) + ['DoAction(Rascal(file: "frame3.as"))']

    return sprite(sprite_id, [frame_1, frame_2, frame_3], frame_comments=True)


def case_comment(case):
    return f"//  {case.number}: {case.description}"


def header():
    lines = [
        f"// {GENERATED_BY}",
        "//",
        "// An AVM1 test clip rewinds with gotoAndStop(1) from frame 3. There",
        "// are two test clips with the same cases and frame scripts:",
        "// timelineDepths with BASE = -16000 and scriptDepths with BASE = 100.",
        "// Case N is at depth BASE + 10 * N.",
        "// A, B = sprites 1, 2 (A exported as expA); E1, E2 = edit texts;",
        "// S1, S2 = shapes (boxes at y 0, 40); TA, TB = static texts (\"a\", \"b\").",
        "// fN = frame N, rN = PlaceObject ratio N. Objects are identified by",
        "// _name and by markedOnFrame: before the rewind, the scripts of",
        "// frames 1 to 3 set it to the frame number on the object at the",
        "// depth of each marked case, unless it is already set.",
        "// Cases in the test clip:",
    ]
    lines += [case_comment(case) for case in TIMELINE_CASES]
    lines += [
        "// Cases in their own 2-frame clips clipN, which play to frame 2,",
        "// stop and are sent back to frame 1. They are identified by",
        "// clipN's bounds and TextSnapshot:",
    ]
    lines += [case_comment(case) for case in NESTED_CASES]
    lines += [
        "// Cases in the 4-frame clips toFrame3 and toFrame4, which go from",
        "// frame 1 to frame 3 or 4 and then back to frame 2:",
    ]
    lines += [case_comment(case) for case in REWIND_CLIP_CASES]

    return lines


def swfasm():
    lines = header() + [
        "Swf(",
        "    version: 8,",
        "    tags: [",
        '        SetBackgroundColor("#FFFFFF"),',
    ]
    lines += FIXED_DEFINITIONS.rstrip("\n").split("\n")

    for name, sprite_id, base in TEST_CLIPS:
        lines.append(f"        // {name}")

        for case in NESTED_CASES:
            lines += nested_case_sprite(case, sprite_id + case.number, base)

        lines += rewind_clip_sprite(sprite_id + REWIND_CLIP_ID_OFFSET, base)
        lines += test_clip_sprite(sprite_id, base)

    for depth, (name, sprite_id, _) in enumerate(TEST_CLIPS, start=1):
        lines.append(
            f'        PlaceObject2(depth: {depth}, character: {sprite_id}, name: "{name}"),'
        )

    lines += [
        "        ShowFrame,",
        "        End,",
        "    ],",
        ")",
    ]

    return "\n".join(lines) + "\n"


def as_array(numbers):
    return "[" + ", ".join(str(number) for number in numbers) + "]"


def cases_as():
    return "\n".join([
        f"// {GENERATED_BY}",
        f"var TIMELINE_CASES = {as_array(case.number for case in TIMELINE_CASES)};",
        "var PLUS_FIVE_CASES = "
        + f"{as_array(case.number for case in TIMELINE_CASES if case.traces_plus_five)};",
        f"var MARKED_CASES = {as_array(case.number for case in TIMELINE_CASES if case.marked)};",
        f"var NESTED_CASES = {as_array(case.number for case in NESTED_CASES)};",
        f"var REWIND_CLIP_CASES = {as_array(case.number for case in REWIND_CLIP_CASES)};",
    ]) + "\n"


def frame2_as():
    lines = [f"// {GENERATED_BY}"]

    for case in TIMELINE_CASES:
        if not case.script:
            continue

        lines += ["", f"// Case {case.number}: {case.description}"]
        lines += [line.format(depth=f"depthOf({case.number})") for line in case.script]

    lines += ["", 'traceDepths(this, "frame 2");', "markObjects(this, 2);"]

    return "\n".join(lines) + "\n"


def main():
    (HERE / "test.swfasm").write_text(swfasm())
    (HERE / "cases.as").write_text(cases_as())
    (HERE / "frame2.as").write_text(frame2_as())


if __name__ == "__main__":
    main()
