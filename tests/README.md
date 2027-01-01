# SWF Conformance Tests

Inside [tests/swfs](tests/swfs) is a large collection of automated tests that
are based around running a SWF and seeing what happens.

To create a test, make a directory that looks like the following, at minimum:

- `directory/`
  - `test.swf`
  - `test.toml`
  - `output.txt`

As best practice, please also include any source used to make the SWF, such as `test.fla` and/or any ActionScript files.

# Test Structure

## test.toml

Except for `num_ticks`, every other field and section is optional.

```toml
# The number of frames of the SWF to run.
num_ticks = 1

# The number of milliseconds to process per tick.
# By default this uses the SWF frame rate.
tick_rate = 16.666

# If true, sleep in between ticks to run at realtime speed.
# Necessary for some timer tests.
sleep_to_meet_frame_rate = false

# If true, log AVM warnings.
# Warnings are special AVM traces that can be produced by Flash Player (but
# don't have to) and can provide insight into what AVM does.  This option can be
# used to disable warnings in case the output does not contain them.
log_warnings = true

# If true, ignore this test.
# Please comment why, ideally link to an issue, so we know what's up.
# Prefer setting `known_failure = true` to ignoring the test.
ignore = false

# If specified, a cfg-like expression that checks if the test can run.
# Useful for platform-specific tests.
#
# Available predicates:
#  * os
#  * arch
#  * family
filter = 'os = "windows"'

# If true, this test is known to fail and the test runner will expect the check against
# the trace output (specified `output_path`) to fail.
# When the test passes in the future, it'll fail and alert that it now passes.
# This will not catch Ruffle panics; if the test is expected to panic, use
#   `known_failure.panic = "panic message"`
# instead (note that 'panicky' tests will be skipped if the test harness is run
# with debug assertions disabled, e.g. with `--release`).
# By default, the test runner will additionally check Ruffle's output against itself
# to detect regressions in failing tests; this can be disabled with
#    `known_failure.ruffle_check = false`.
known_failure = false

# Path (relative to the directory containing test.toml) to the SWF to run.
# Has to be `test.swf` or `test.<something>.swf`, to tell it apart from other SWFs used by the test.
swf_path = "test.swf"

# Path (relative to the directory containing test.toml) to the expected output
output_path = "output.txt"

# If true, all network requests will be included in the output.
log_fetch = false

# Sometimes floating point math doesn't exactly 100% match between Flash and Rust.
# If you encounter this in a test, the following section will change the output
# testing from "exact" to "approximate" (when it comes to floating point numbers, at least).
[approximations]

# Should output lines solely consisting of a single number be subject to approximations?
bare_numbers = false

# A list of regex patterns with capture groups to treat as approximate numbers.
number_patterns = []

# The upper bound of any rounding errors.
# Default is the difference between 1.0 and the next largest representable number.
epsilon = 0.0

# The default relative tolerance for testing values that are far-apart.
# Default is the difference between 1.0 and the next largest representable number
max_relative = 0.0

# Options for the player used to run this SWF.
[player_options]

# How long can ActionScript execute for before being forcefully stopped.
max_execution_duration = { secs = 15, nanos = 0 }

# The size of the player. Defaults to the SWF's stage size.
viewport_dimensions = { width = 100, height = 100, scale_factor = 1 }

# If this test requires a renderer to run.
# Optional will run the test without the renderer when it's unavailable
# and will skip comparing visual outputs.
with_renderer = { optional = false, sample_count = 4 }

# If this test requires an audio backend to run.
with_audio = false

# If this test requires a video decoder backend to run.
with_video = false

# The runtime to emulate ("FlashPlayer" or "AIR"). Defaults to "FlashPlayer".
runtime = "AIR"

# The version of the player to emulate. If not set, it uses Ruffle's default one.
# It has one to four parts (e.g. "32", "10.3" or "10.3.183.90"), where an incomplete version
# stands for the last version starting with it.
version = "32"

# The platform of the Flash Player the expected output comes from, where its
# behavior differs between platforms: "windows", "linux" or "macos".
# If not set, the platform is unknown, and the player's default (Windows) is
# used, regardless of the host OS.
platform = "linux"

# The value of the `allowNetworking` parameter: "all", "internal", or "none".
# Defaults to "all".
allow_networking = "all"

# Whether Ruffle's default font should be available.
# It's not recommended to enable this option, as it will introduce differences
# in behavior between Ruffle and Flash.
with_default_font = false

# Which backend should be used for device font rendering.
device_font_renderer = "freetype"

# A list of image comparisons to perform during the test. This block is repeatable infinitely, as long as each name is unique.
# The comparison part of a test is optional and only runs when `imgtests` feature is enabled
# This requires a render to be setup for this test
[image_comparisons.COMPARISON_NAME] # COMPARISON_NAME is a name of this particular image

# If true, this image comparison is known to fail and the test runner will expect it to fail.
# When the comparison passes in the future, it'll fail and alert that it now passes.
known_failure = false

# The tolerance per pixel channel to be considered "the same".
# Increase as needed with tests that aren't pixel perfect across platforms.
# Prefer running tests with higher sample count to make a better use of this option.
tolerance = 0

# Maximum number of outliers (pixel channel) allowed over the given tolerance levels.
# Increase as needed with tests that aren't pixel perfect across platforms.
max_outliers = 0

# When to trigger this capture.
# Options are last_frame (default), fs_command, or a frame/tick number (1-based).
# Only one image may exist per frame/tick number or last_frame.
trigger = "last_frame"

# A list of checks to perform during image comparison.
# They can be used instead of providing a single check in `image_comparisons.COMPARISON_NAME`.
# Every applicable check is being executed for each image.
[[image_comparisons.COMPARISON_NAME.checks]] # COMPARISON_NAME is a name of this particular image

# Same as `image_comparisons.COMPARISON_NAME.tolerance`, but for this particular check.
tolerance = 0

# Same as `image_comparisons.COMPARISON_NAME.max_outliers`, but for this particular check.
max_outliers = 0

# Filter is a cfg-like expression (with the same format as the top-level `filter` key) that checks if this
# particular check should be performed. It can be used to add different checks for e.g. different platforms.
filter = 'arch = "aarch64"'

# Which build features are required for this test to run.
[required_features]

# If LZMA support is enabled in this build
lzma = false

# If JPEG XR support is enabled in this build
jpegxr = false

# List of frame-based audio assertions.
[audio_assertions.ASSERTION_NAME]

# List of frames where the assertions should be performed.
# Both `from` and `to` are inclusive.
frames = [2, 3]
# or
frames = { from = 2, to = 4 }

# The maximum allowed audio amplitude.
max_amplitude = 0.5

# The lowest acceptable maximum amplitude.
# The max is calculated per frame.
min_max_amplitude = 0.4

# If true, this audio assertion is known to fail and the test runner will expect it to fail.
# When the assertion passes in the future, it'll fail and alert that it now passes.
known_failure = false

# SharedObject options for the exact storage key used by the SWF (e.g.
# localhost/test.swf/RuffleTest). This block is repeatable.
[shared_objects."localhost/test.swf/RuffleTest"]

# Path (without the .sol suffix) to preload into storage before the SWF runs.
# Optional; omit this when the test does not need preloaded data.
load = "initial"

# Path (without the .sol suffix) to compare against after the SWF runs.
# Optional; omit this for a load-only fixture.
# Usually a file matching what Flash Player would generate.
expected = "expected"

# If true, Flash Player's serialized output is non-deterministic for this
# SharedObject. The runner compares against expected.ruffle.sol instead of
# requiring expected.sol. The corresponding expected.sol file must not exist.
# This cannot be combined with known_failure.
nondeterministic = false

# If true, this SharedObject is known to fail its comparison against Flash.
# This requires expected to be set and uses both expected.sol and
# expected.ruffle.sol. It cannot be combined with nondeterministic.
known_failure = false

# A single device font provided for this test.
[fonts.FONT_NAME] # FONT_NAME is a name of this particular font

# Font family, name of the font used when looking up fonts.
family = "Test Font"

# Path to the file containing the font.
path = "font_file.ttf"

# Whether the font should be considered as bold.
bold = true

# Whether the font should be considered as italic.
italic = true

# A single device font sort provided for this test.
# Font sort defines a list of fonts that should be used for a particular query.
[font_sorts.FONT_SORT_NAME] # FONT_SORT_NAME is a name of this particular font sort

# Font family, name of the queried font.
family = "Test Font"

# Whether the queried font is bold.
bold = true

# Whether the queried font is italic.
italic = true

# Sorted list of fonts returned for this particular query.
sort = ["Test Font 1", "Test Font 2"]

# Lists of device fonts defined for Flash's default fonts.
[default_fonts]
sans = ["Test Font", "Test Font Fallback"]
serif = ["Test Font", "Test Font Fallback"]
typewriter = ["Test Font", "Test Font Fallback"]
japanese_gothic = ["Test Font", "Test Font Fallback"]
japanese_gothic_mono = ["Test Font", "Test Font Fallback"]
japanese_mincho = ["Test Font", "Test Font Fallback"]

# Support for multiple configurations (see the 'Multiple tests' section for more details)
# Fields specified here will override the 'default' values provided in the rest of the document.
[subtests.SUBTEST_NAME]
# ...

# To make tests easier to maintain, we encourage programmatic compilation of source files where possible.
# Multiple compiler steps can be included in a single test.
# This cannot be overridden in subtests; instead, any subtest will trigger all compiler steps.
[[compilers]]

# Rascal can be used to compile AVM1 code.
type = "Rascal"

# The SWF to compile.
target = "test.swf"

# A list of AS scripts (not classes) to compile.
scripts = ["test.as", "other.as"]

# A list of class names (not paths) to compile.
classes = ["foo.Bar", "SomeClass"]

# A list of pcode files to compile.
pcode = ["test.pcode"]

# The SWF version to compile for (see https://github.com/ruffle-rs/ruffle/wiki/SWF-version-chart).
# This is required!
swf_version = 15

# The frame rate to compile the swf with.
frame_rate = 24

# The display region of the stage, in pixels. You can usually get away with just specifying max, not min.
stage_rect = { x_min = 0.0, y_min = 0.0, x_max = 550.0, y_max = 400.0 }

# Whether the SWF is allowed to use the network.
# If true, the SWF can access the network but not local files.
# If false (default), the SWF can access local files but not the network.
use_network = false

# What optimization passes should run during code generation.
# The default is to match Flash's compiler (all enabled), but this may not be desirable for some tests.
optimizations = {
  # Whether to evaluate constant expressions and fold in the results.
  # For example, `1 + 2` will be folded to `3`.
  fold_constants = true,

  # Whether to promote variables to registers, enabling the `DefineFunction2` opcode.
  promote_variables_to_registers = true,
}

[[compilers]]

# asc can be used to compile AVM2 code.
type = "Asc"

# The SWF to compile.
target = "test.swf"

# The root class name to use.
class = ""

# A list of all source files to compile.
scripts = ["test.as", "other.as"]

# Same as in "Rascal".
swf_version = 15

# Translation of the display region of the stage, in pixels.
stage_transform = { x = 0.0, y = 0.0 }

# Same as in "Rascal".
use_network = false

# Whether to enable asc optimizations.
optimize = true

# Whether to include debug info in the bytecode.
debug = false

[[compilers]]

# swfasm can be used to compile a textual representation of a SWF file.
# It gives full control over the tags, e.g. multiple frames, sprites and placements,
# or hand-crafted tags and bytecode. AVM1 code can be embedded from ActionScript using Rascal.
# See https://github.com/kjarosh/swfasm for the format.
# Not all tags are supported yet; unsupported ones can be written using the `Raw` tag,
# which should be replaced with a proper one once swfasm supports it.
type = "Swfasm"

# The SWF to compile.
target = "test.swf"

# The swfasm source file. Paths of files referenced in it are relative to its directory.
source = "test.swfasm"

[[compilers]]

# PixelBender can be used to assemble a Pixel Bender shader from its textual representation.
# See `render/pixel_bender/assembly_tests/tests` for examples of the format.
# Compiler steps run in order, so list it before a "Swfasm" step that embeds the shader.
type = "PixelBender"

# The shader to assemble.
target = "shader.pbj"

# The source file of the shader.
source = "shader.pbasm"
```

## Multiple tests

Sometimes, you may want to test a given `test.swf` several times with different settings.
For this situation, a `[subtests]` section can be added for each distinct configuration to be tested;
each configuration will be ran as a separate test.

For example, if `test.swf` has different output depending on the Flash Player version, the following
`test.toml` could be used:

```toml
num_ticks = 1
# other common settings...

[subtests.fp9]
output_path = "output.fp9.txt"
player_options.version = "9"

[subtests.fp10]
output_path = "output.fp10.txt"
player_options.version = "10"
```

Subtests can also run different SWFs, for example the same source compiled for several SWF versions:

```toml
num_ticks = 1

[subtests.swf9]
swf_path = "test.swf9.swf"
output_path = "output.swf9.txt"

[subtests.swf10]
swf_path = "test.swf10.swf"
output_path = "output.swf10.txt"

[[compilers]]
type = "Asc"
target = "test.swf9.swf"
class = "Test"
scripts = ["Test.as"]
swf_version = 9

[[compilers]]
type = "Asc"
target = "test.swf10.swf"
class = "Test"
scripts = ["Test.as"]
swf_version = 10
```

## Quit on demand

`fscommand("quit")` is enabled for tests, and will end the test at the end of this frame or tick.

You can use this to end a test prematurely before the set number of iterations elapses, which may be useful for timer
tests.
