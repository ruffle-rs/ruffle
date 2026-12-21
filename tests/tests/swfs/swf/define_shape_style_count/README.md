# DefineShape style counts

These tests check how the fill and line style counts of `DefineShape` and
`DefineShape2` are read when their first byte is `0xff`: as a plain count of
255, or followed by an extended `u16` count.

`swf1/` and `swf2/` contain the same test in SWF 1 (before `DefineShape2`
existed) and SWF 2.

There are no scripts. `DefineShape` tags with the tested counts are written
with extended style counts. `DefineShape2` tags are written as raw bytes.

## Shapes

A 140x140 stage with these shapes, in the order they are defined and placed:

| Position            | Tag            | Styles                |
|---------------------|----------------|-----------------------|
| square at (10, 10)  | `DefineShape`  | 300 fill styles       |
| square at (10, 55)  | `DefineShape2` | 300 fill styles       |
| line at x = 75      | `DefineShape`  | 300 line styles       |
| line at x = 105     | `DefineShape2` | 300 line styles       |
| square at (10, 100) | `DefineShape`  | green marker, 1 style |

Shapes with fill styles have no line styles, and the other way around.
Squares are 30x30 px. Lines are 10 px wide and vertical, and they extend past
the top and bottom of the stage, so that their round caps aren't visible. The
marker is a regular shape, which shows that the player hasn't stopped at any of
the shapes before it.

```
Fill styles:
ff 2c 01              fill style count: extended, 300
00 00 00 ff x43       fill styles 1-43: blue
00 ff 00 00           fill style 44: red
00 00 00 ff x255      fill styles 45-299: blue
00 00 00 00           fill style 300: black
00                    line style count
90                    9 fill bits, 0 line bits
...                   square with fill style 1 = 300

Line styles:
00                    fill style count
ff 2c 01              line style count: extended, 300
c8 00 00 00 ff x43    line styles 1-43: 10 px, blue
c8 00 ff 00 00        line style 44: 10 px, red
c8 00 00 00 ff x255   line styles 45-299: 10 px, blue
c8 00 00 00 00        line style 300: 10 px, black
09                    0 fill bits, 9 line bits
...                   line with line style 300
```

The color shows how the shape was read:

* black: the extended count is read and style 300 is used,
* red: the extended count is read, but the style index is truncated to 8 bits
  (300 & 0xff = 44),
* blue: a different style is used,
* anything else: the extended count isn't read. `ff` is then read as a plain
  count of 255, and the rest of the tag is misread: for fill styles, the first
  style has an invalid fill style type (`0x2c`), and for line styles, the shape
  records are read from the middle of the style data. The result is undefined.

## Subtests

Each test runs the same SWF in two subtests, `fp32` with Flash Player 32 and
`fp2` with Shockwave Flash 2.0. Both compare an image, which is a screenshot
of the stage taken in that player.

There are no scripts, so the trace output only contains warnings logged by
Flash Player. It is taken from Flash Player 32 and used for both subtests,
since Shockwave Flash 2.0 has no debugger.
