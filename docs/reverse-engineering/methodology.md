# Reverse Engineering Methodology

> [!IMPORTANT]
> This guide is not legal advice.
> You are responsible for following the laws
> of your jurisdiction and any license agreements that apply to you, such as
> [Adobe's licenses](https://www.adobe.com/legal/licenses-terms.html).
> The techniques described here are limited to observing, studying, and testing
> how Flash Player functions while loading and running a copy you are entitled
> to use, as permitted by Article 5(3) of the European Union's
> [Directive 2009/24/EC](https://eur-lex.europa.eu/eli/dir/2009/24/oj).

Reverse engineering Flash Player can be thought of as the scientific method
applied to a black box: feed it SWFs, observe what it does, propose
explanations, and try to prove them wrong.

It can be helpful to think about it in phases:

1. [discovery](#discovery),
2. [observation](#observation),
3. [hypotheses](#hypotheses),
4. [falsification](#falsification),
5. [conclusions](#conclusions).

They're not strict steps.
You'll often loop between them, skip some, or find out halfway through that the
issue is somewhere else than you thought.

Two running examples are used throughout this document.
Expand them to follow each one through all phases.

## Discovery

Discovery starts from a concrete gap: a bug report, a real-world SWF that
misbehaves in Ruffle, a spec detail that's ambiguous or missing, or an opcode
or API that isn't implemented yet.

The goal of this phase is to pin down where exactly the incompatibility with
Flash Player is, and create the smallest SWF that exercises it in isolation,
called the *minimal working example* (MWE).

It usually comes down to analyzing your initial SWF and either guessing, or
scoping the SWF down until you find the piece that causes issues.

Having the MWE is crucial for the next phases.
Using the initial SWF as a starting point is a trap: there are too many
variables, and your fix will become specific to that SWF.
Ruffle is meant to support all kinds of content.

That doesn't mean the initial SWF is useless!
You've used it to create the MWE, and you'll use it at the very end to verify
whether your fix worked.

<details>
<summary>Running example 1</summary>

> You noticed that in Flash Player, a value read back from a property `prop`
> isn't always the value that was set.
> Ruffle returns the value unchanged.
>
> In this case this phase is pretty straightforward: the issue is already
> isolated, so you can go to the next phase.

</details>

<details>
<summary>Running example 2</summary>

> You found a SWF game in which the game title is displayed as a black
> rectangle.
> When running the SWF in Flash Player, the title renders properly.
>
> You decompiled the SWF but didn't find anything interesting.
> It happens: SWFs can be big and complex, and the goal of this phase is to
> simplify and learn.
>
> You copied the SWF and started editing it: you removed the majority of tags
> and code, leaving only one frame with the title screen.
> It still reproduces the issue: Ruffle displays a black rectangle while Flash
> Player doesn't.
>
> Next, you remove the `DoABC` tag with code.
> The black rectangle disappears together with the title, which suggests the
> issue may be with some API that behaves differently in Ruffle.
>
> Inside `DoABC` you notice the following code:
>
> ```as
> title.copyPixels(title, new Rectangle(5, 5, 205, 105), new Point(0, 0));
> ```
>
> When you remove it, Ruffle displays the title properly!
> The issue has to be in this exact line.
>
> You look at Ruffle's implementation of `BitmapData.copyPixels` and see that it
> is fully implemented.
> What's more, when you craft a simple SWF that uses `copyPixels`, everything
> works properly in Ruffle.
>
> Something must be different between the game and your MWE.
> SWF version?
> Whether the `BitmapData` is transparent?
>
> But wait!
> The game's code is a bit peculiar: `copyPixels` is used to copy pixels from
> `title` into itself!
> When you do that in your MWE, you can see the same black rectangle again.
> You've got the culprit: copying pixels from a bitmap into itself is broken.

</details>

## Observation

Now you know exactly where the issue is, but you don't know how to fix it yet.
The goal of the observation phase is to come up with a lot of test cases (one
or more SWFs) related to the issue and gather *evidence*: observable outputs
(traces, visuals, sound, network activity) produced by those SWFs in Flash
Player.

Evidence is the most important information you possess while reverse
engineering.
It's objective and can be used in every phase of the process.
The more evidence you have, the more informed your decisions will be.

When coming up with test cases, cover the whole range of inputs (small values,
large values, negative values, empty values, wrong types) and edge cases.
It's often edge cases that cause bugs in Ruffle, so it's better to take them
into account right away instead of making mistakes in the architecture and
fixing them later.

Consult Adobe's documentation, but never believe it!
*The documentation is not evidence.*
It's often incomplete or wrong, so test every claim it makes.

Write test cases without looking at what Ruffle currently does.
Ruffle's code is a good source of ideas about *what* to test, but not about
what the result should be.

<details>
<summary>Running example 1</summary>

> You set `prop` to a few values and trace them back:
>
> ```as
> o.prop = 1;
> trace(o.prop); // 1
> o.prop = 2.5;
> trace(o.prop); // 2
> o.prop = 3.1;
> trace(o.prop); // 3
> ```

</details>

<details>
<summary>Running example 2</summary>

> You come up with a list of tests where a bitmap has pixels copied over itself:
> transparent and opaque bitmaps, zero-size source rectangles, source and
> destination out of bounds, negative coordinates, etc.
>
> This can be tested in two ways: with visual tests, or by reading the pixels
> back and tracing them.

</details>

## Hypotheses

A hypothesis is a claim: a proposed explanation of the observed behavior that
is based on evidence.
You can have several competing hypotheses, but each should be the simplest
explanation of the evidence you can think of.

The most important hypothesis you're going to come up with is the code you're
going to write!
An implementation is a hypothesis expressed as code, and every test is an
experiment that checks it.

<details>
<summary>Running example 1</summary>

> All outputs are integers, and the fractional part is always dropped.
> The simplest hypothesis is that `prop` rounds values down, like `floor()`.
>
> For contrast, saying that 2.5 results in 2, 3.1 results in 3, and other values
> are left unchanged also fits the evidence, but it's not the simplest
> explanation.

</details>

<details>
<summary>Running example 2</summary>

> In all your tests, Flash Player copies the pixels as if the source were a
> different bitmap than the destination.
> The reasonable way to implement that is to copy the source rectangle to a
> temporary buffer first, and then from that buffer to the destination.

</details>

## Falsification

A hypothesis that fits the evidence you have isn't necessarily right.
Before trusting it, try to prove it wrong.

Construct new test cases specifically designed to break the hypothesis: inputs
the original observations didn't cover, boundary conditions, and combinations
with other features that might interact with this one.
Ask yourself: if the hypothesis were wrong, which input would show it?
Then run those cases in Flash Player.

If a case doesn't match the hypothesis, go back to the observation phase with
the new evidence and refine or replace the hypothesis.
Repeat until you can no longer find a counterexample with reasonable effort.

Coming up with good counterexamples isn't always easy.
Knowing which other features might interact with the one you're investigating
often takes extensive knowledge of Ruffle and Flash Player.
If you're not sure what else to try, feel free to ask on the
[Discord server](https://discord.gg/ruffle).

<details>
<summary>Running example 1</summary>

> Only positive values were tested, and for them, rounding down and dropping the
> fractional part are the same thing.
> So you try a negative value:
>
> ```as
> o.prop = -2.5;
> trace(o.prop); // -2
> ```
>
> That breaks the hypothesis.
> With the new evidence, the simplest explanation is truncation toward zero.
>
> But it's not the only one: rounding to the nearest integer with ties toward
> zero, or with ties to even, fits all the evidence too.
> To rule them out, you try values with a fractional part above one half
> (`2.7`), and other ties (`3.5`, `-3.5`).
>
> You try to break it again: values close to an integer (`2.9999999999999996`),
> values too large to have a fractional part, `-0`, `NaN`, and infinities.

</details>

<details>
<summary>Running example 2</summary>

> Your MWE copied up and to the left.
> For that direction, copying through a temporary buffer gives the same result
> as copying pixel by pixel in place, so it can't tell the two apart.
> You add cases that overlap in every direction.
>
> When the destination is below the source, or directly to the right of it,
> Flash Player smears the pixels: the copy reads pixels it has already
> overwritten.
> That breaks the hypothesis.
> There's no temporary buffer, and pixels are copied in place, in a specific
> order.
>
> The direction of the smearing suggests copying row by row from the top, and
> left to right within each row.
> You try to break that too, with overlaps of a single pixel, and with
> `mergeAlpha` enabled.

</details>

## Conclusions

Once the hypothesis has survived falsification, it can be implemented in
Ruffle.

The test cases from the observation and falsification phases are worth keeping
as SWF tests under [`tests/swfs`](../../tests/README.md) -- they're the
evidence the implementation is based on.
And the SWF you started with is a good final check that the fix works.

If some uncertainty remains, a comment in the test or the code helps whoever
looks at it next.

<details>
<summary>Running example 1</summary>

> Every new case matches truncation toward zero, so you implement `prop` that
> way in Ruffle.
>
> All the values you've tried, from the first `1` to `NaN` and infinities, go
> into a single SWF test, and Ruffle now passes it.
> The test covers values you didn't need for the hypothesis itself, such as the
> large ones, so it will catch a regression in them too.

</details>

<details>
<summary>Running example 2</summary>

> Copying in place in that order explains every case, so you implement it in
> Ruffle, even though a temporary buffer would seem more correct.
> Content may depend on the smearing, and Ruffle has to reproduce it.
>
> All the cases, from the observation phase as well as the overlapping ones,
> become SWF tests, and Ruffle passes all of them, not only the one from the
> game.
> Finally, you run the original game, and its title renders properly.

</details>
