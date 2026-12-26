# Reverse Engineering Floating-Point Computations

> [!IMPORTANT]
> This guide is not legal advice.
> You are responsible for following the laws
> of your jurisdiction and any license agreements that apply to you, such as
> [Adobe's licenses](https://www.adobe.com/legal/licenses-terms.html).
> The techniques described here are limited to observing, studying, and testing
> how Flash Player functions while loading and running a copy you are entitled
> to use, as permitted by Article 5(3) of the European Union's
> [Directive 2009/24/EC](https://eur-lex.europa.eu/eli/dir/2009/24/oj).

Content relies on numeric results more than you might expect: positions,
collisions, hashes, random number generators, and game logic in general.
A difference of a single ULP can accumulate into a visible one, so the goal is
to match Flash Player exactly, bit for bit... at least where that's possible.
Where it isn't, there's some consolation: floating-point numbers are
approximations by nature, so content can usually live with a few ULPs of
difference.

## IEEE 754

Flash Player represents numbers using the IEEE 754 standard.
Numbers in ActionScript (`Number` in AVM2, and all numbers in AVM1) are 64-bit
floats, also known as doubles.
Internally, though, some values are stored or computed as 32-bit floats, which
have less precision and a smaller range.

A difference of one ULP (unit in the last place) means two floats are neighbors:
there's no other representable value between them.

If you're not familiar with floating-point numbers, these are good places to
start:

- [Floating-point arithmetic](https://en.wikipedia.org/wiki/Floating-point_arithmetic)
  and [IEEE 754](https://en.wikipedia.org/wiki/IEEE_754) on Wikipedia,
- [What Every Computer Scientist Should Know About Floating-Point Arithmetic](https://docs.oracle.com/cd/E19957-01/806-3568/ncg_goldberg.html)
  by David Goldberg,
- [float.exposed](https://float.exposed/), for inspecting the bits of individual
  values.

## General tips

Before diving deeper, here are some tips that apply to working with
floating-point numbers in general.

### Don't (always) trust traced numbers

Converting a number to a string loses information.
AVM1 shows at most 15 significant digits, so many distinct values trace the
same.
The conversion itself is a behavior that has to be matched too, so you don't
want it to get in the way of testing something else.

Ruffle's number-to-string conversion matches Flash Player in most cases, but not
all of them.
At the time of writing, some edge cases, such as subnormal values, are still
converted differently.

That's why you might find it useful to trace bits instead.
In AVM2, write the number to a `ByteArray` and print the bytes as hex:

```as
function hex(n:Number):String {
    var bytes:ByteArray = new ByteArray();
    bytes.writeDouble(n);
    var result:String = "";
    for (var i:int = 0; i < bytes.length; i++) {
        var byteHex:String = (bytes[i] & 0xFF).toString(16);
        result += byteHex.length < 2 ? "0" + byteHex : byteHex;
    }
    return result;
}
```

AVM1 has no `ByteArray`, but multiplying and dividing by powers of two is exact
(as long as the result doesn't overflow or underflow).
You can scale a number until it's an integer and split it into parts small
enough to be traced exactly.

Some values need special care: `-0` may trace as `0` (check `1 / n`), and there
are many `NaN` bit patterns.

### Construct inputs from bits

Number literals in the source are converted by the compiler, which may round
them differently than you expect.
When an input has to be exact, build it from bits (e.g. with
`ByteArray.readDouble`) or from arithmetic that is exact.

This also makes it easy to test the neighbors of interesting values, such as the
numbers right below and right above a tie in rounding.

### Find the storage format

Many values aren't stored as 64-bit floats.
The SWF format uses twips (1/20 of a pixel), 8.8 and 16.16 fixed point, 32-bit
floats and integers, and a property may store a value you set in any of those.

Set a property to a sweep of values and read each one back.
The size of the steps between distinct results reveals the precision, and the
values between the steps reveal how they are rounded.
Check whether the value is clamped or wraps around for large inputs.

A few values are enough to tell whether something is a 32-bit float, as it has
both less precision and a smaller range than a 64-bit one.
A 32-bit float would turn `16777217` into `16777216`, `3.5e38` into `Infinity`,
and `1e-46` into `0`.

### Identify rounding

When a value is rounded, determine exactly how:

- ties (`0.5`, `1.5`, `-0.5`, `-1.5`) distinguish round half up, half away from
  zero, half to even, etc.,
- negative numbers distinguish truncation from floor,
- neighbors of ties (one ULP below and above) show whether rounding happens on
  the value you passed in or on something computed from it,
- large values, `NaN`, infinities, and `-0` show how out-of-range values are
  handled.

## Reverse engineering computations

A very common scenario is having to reverse engineer a computation $f$ with some
inputs and some outputs:

$$
  f(i_1, i_2, \ldots) = (o_1, o_2, \ldots)
$$

An example might be setting a property and reading it back ($f(i) = o$):

```as
obj.prop = i;
var o = obj.prop;
```

or matrix multiplication:

$$
  f(a_1, b_1, c_1, d_1, t_{x1}, t_{y1}, a_2, b_2, c_2, d_2, t_{x2}, t_{y2})
  = (a, b, c, d, t_x, t_y)
$$

```as
var m = new Matrix(a1, b1, c1, d1, tx1, ty1);
m.concat(new Matrix(a2, b2, c2, d2, tx2, ty2));
var o = [m.a, m.b, m.c, m.d, m.tx, m.ty];
```

Note that sometimes $f$ might also depend on hidden state!

The good news is that if $f$ is deterministic (which is usually the case), it
can in principle be reverse engineered perfectly, because each input can only
take finitely many values.
The bad news is that with just two 64-bit inputs, trying all combinations would
take almost a thousand times the age of the universe, even at $10^{18}$
evaluations per second (the speed of the fastest supercomputers at the time of
writing).

So the goal of this section is to describe how to reverse engineer such
computations in a reasonable amount of time.
:)

Roughly, the steps are:

1. [identify the algorithm](#identify-the-algorithm),
2. [match non-finite inputs](#match-non-finite-inputs),
3. [match precision](#match-precision),
4. [match accuracy](#match-accuracy).

Remember to apply them in order!
People sometimes (and LLMs usually) start by matching accuracy, but that only
overfits the algorithm to specific values instead of matching its shape.
Start with the big picture, and only then focus on the details.

### Identify the algorithm

Usually $f$ is a well-known operation (e.g. matrix multiplication), and there's
only a handful of algorithms that might reasonably be used to implement it.
The first step is to figure out which of them it roughly is.

That's usually pretty easy: all of them are mathematically correct, but in
IEEE 754 arithmetic their results can differ a lot.
One of the easiest ways to tell them apart is numerical stability.
Each algorithm has its own inputs for which it's unstable, so checking those
inputs shows which algorithm is being used.

For example, the length of a vector can be computed as $\sqrt{x^2 + y^2}$, which
overflows to $\infty$ when $x \approx 10^{200}$, even though the result itself
is representable.
An algorithm that scales the values first doesn't have that problem, so a single
input is enough to tell the two apart.

Similarly, linear interpolation between $a$ and $b$ can be computed as
$a + (b - a) \cdot t$ or as $a \cdot (1 - t) + b \cdot t$.
With $a = 10^{20}$, $b = 1$, and $t = 1$, the first one loses $b$ entirely in
$b - a$, because $a$ is much bigger, and returns $0$.
The second one returns exactly $1$.

### Match non-finite inputs

When you know the rough shape of the algorithm and its numerical stability,
there's a different technique that can help you reverse engineer the
implementation.
(And by reverse engineer I mean match the observable behavior, because that's
what the content depends on!)

IEEE 754 has special values that aren't finite numbers: `Infinity`, `-Infinity`,
and `NaN`.
They follow these propagation rules (where $n$ is any finite number, and $x$ is
any value):

  | Addition                       | Multiplication                              | Division                           |
  | ------------------------------ | ------------------------------------------- | ---------------------------------- |
  | $\infty + n = \infty$          | $\infty \cdot n = \pm\infty$ for $n \neq 0$ | $\infty / n = \pm\infty$           |
  | $\infty + \infty = \infty$     | $\infty \cdot \infty = \infty$              | $\infty / \infty = \text{NaN}$     |
  | $\infty - \infty = \text{NaN}$ | $\infty \cdot 0 = \text{NaN}$               | $n / \infty = \pm0$                |
  | $\text{NaN} + x = \text{NaN}$  | $\text{NaN} \cdot x = \text{NaN}$           | $n / 0 = \pm\infty$ for $n \neq 0$ |
  |                                |                                             | $0 / 0 = \text{NaN}$               |

Based on those rules, you can probably already see how feeding these values in
and observing the outputs reveals which operations are performed, and in what
order.

For instance, take the two linear interpolation formulas from
[the previous section](#identify-the-algorithm) and set $a = \infty$, $b = 1$,
and $t = 0$:

$$
  a + (b - a) \cdot t = \infty + (1 - \infty) \cdot 0
                      = \infty + (-\infty) \cdot 0
                      = \infty + \text{NaN} = \text{NaN}
$$

$$
  a \cdot (1 - t) + b \cdot t = \infty \cdot 1 + 1 \cdot 0 = \infty + 0 = \infty
$$

A single input is enough to tell them apart.

Non-finite values also reveal shortcuts.
Matrix concatenation computes $a = a_1 a_2 + b_1 c_2$, but an implementation
might skip the second product when $b_1 = 0$.
With $b_1 = 0$ and $c_2 = \infty$, the full formula returns $\text{NaN}$,
because $0 \cdot \infty = \text{NaN}$, while the shortcut returns $a_1 a_2$.

Finally, $\text{NaN}$ shows which inputs each output depends on.
Set one input to $\text{NaN}$, and every output that uses it, even through a
product with $0$, becomes $\text{NaN}$ too.
The exception is comparisons: clamping, `min`, `max`, and branches may drop
$\text{NaN}$, which tells you that there's a comparison along the way.

### Match precision

Once non-finite inputs behave the same, results for finite inputs should be
close, but they may still differ by more than a few ULPs.
That usually means some value along the way is stored with less precision than a
64-bit float: as a 32-bit float, or in a fixed-point format such as twips.
The goal of this step is to find every such value.

At this point you can assume that the shape of the algorithm is correct, so what
remains is to pick inputs, based on that algorithm, that pinpoint the precision
used in each of its expressions.
While Flash Player uses 64-bit precision for ActionScript numbers, it often uses
32-bit precision for intermediate values.
There might also be values with twip precision or in other fixed-point formats
along the way.

For values you can read back, see
[Find the storage format](#find-the-storage-format).
Inputs and intermediate values are hidden, but you can still probe them: pick
inputs for which the rest of the computation is exact (small integers, powers of
two), and give the probed value bits that a 32-bit float can't hold.
A 32-bit float has a 24-bit significand, so near $1$ it can't represent anything
finer than $2^{-23}$, while a 64-bit float goes down to $2^{-52}$.
This works differently for values very close to $0$ though, because of subnormal
values.

For example, say the algorithm computes `x * x`, and the rest of it is exact.
There are three likely ways it might be evaluated.
Here $\text{f32}$ and $\text{f64}$ convert a value to a 32-bit and a 64-bit
float, and a multiplication uses the precision of its operands:

1. $x \cdot x$, all in 64 bits,
2. $\text{f64}(\text{f32}(x)) \cdot \text{f64}(\text{f32}(x))$, where the input
   is stored as a 32-bit float, but multiplied in 64 bits,
3. $\text{f32}(x) \cdot \text{f32}(x)$, where both the input and the
   multiplication are 32-bit.

To tell (1) apart from the others, use $x = 1 + 2^{-30}$.
A 32-bit float rounds it to $1$, so (2) and (3) return $1$, while (1) returns
$1 + 2^{-29}$.

To tell (2) and (3) apart, the input has to survive the conversion to 32 bits,
so that only the product is rounded.
Use $x = 1 + 2^{-13}$, which is exact in both formats.
Its square, $1 + 2^{-12} + 2^{-26}$, is exact in 64 bits, so (2) returns it, but
(3) rounds it to $1 + 2^{-12}$.

Instead of precision, you can also use range to tell (2) and (3) apart, as a
32-bit float can't hold values above about $3.4 \cdot 10^{38}$.
With $x = 10^{20}$, the input fits in a 32-bit float, but its square doesn't, so
(3) overflows to $\infty$, while (1) and (2) return roughly $10^{40}$.

Once you know where the precision is lost, store the values in the same format
at the same points in Ruffle.
For fixed-point formats, also check how values are rounded (see
[Identify rounding](#identify-rounding)).

### Match accuracy

At this point the shape of the algorithm and the precision of its values are
correct, but the output might still be off by a few ULPs.
That's usually caused by small differences in how the expressions are written,
which are mathematically equivalent but round differently.

For example, dividing several values by the same number $b$ is often optimized
by computing $1 / b$ once and multiplying by it, so $a / b$ becomes
$a \cdot (1 / b)$.
Division rounds once, but $a \cdot (1 / b)$ rounds twice: first $1 / b$, then
the product.
The second rounding can push the result one ULP away from $a / b$.

To find out which one is used, pick inputs where one of them is exact.
With $a = b$, $a / b$ is always exactly $1$, while $a \cdot (1 / b)$ isn't.
For instance, with $a = b = 49$, $1 / 49$ rounds down, and $49 \cdot (1 / 49)$
returns $1 - 2^{-53}$, i.e. $0.9999999999999999$.

The same approach works for other deviations, such as the order of additions, as
$(a + b) + c$ and $a + (b + c)$ don't always round the same way:
$(0.1 + 0.2) + 0.3$ is $0.6000000000000001$, but $0.1 + (0.2 + 0.3)$ is $0.6$.
For each one, find inputs where the candidates round differently, and check
which result Flash Player returns.

## Platform-dependent results

Everything so far assumed that the computation is built from basic operations:
addition, subtraction, multiplication, division, and square root.
IEEE 754 requires them to be correctly rounded, i.e. to return the exact result
rounded to the nearest float, so a single operation gives the same result on
every platform.

Flash Player is native code compiled separately for each platform, though, and
not everything it does is a basic operation.
That's where results can start to depend on the compiler, the operating system,
or even the CPU.

### Math library functions

Functions such as $\sin$, $\exp$, $\log$, or $\text{pow}$ aren't basic
operations, and IEEE 754 doesn't require them to be correctly rounded.
Each math library implements them differently, and their results often differ by
an ULP or so.

When Flash Player calls the platform's math library, its results depend on the
operating system, so the Windows, macOS, and Linux versions may disagree.
Ruffle has the same problem: Rust's `f64::sin` and similar functions also call
the platform's math library, so Ruffle might not even agree with itself across
platforms.
Matching such a function exactly means picking the platform to match, and
reimplementing its library's algorithm in Ruffle.

### CPU instructions

Some CPU instructions compute more than basic operations, and their results are
specific to the CPU.

The x87 instructions `fsin`, `fcos`, and `fptan` compute trigonometric functions
in hardware.
They reduce the argument using an approximation of $\pi$ with only 66 bits, so
their results are inaccurate for large arguments, and differ from any math
library.

Be cautious about instruction set extensions too, as some of their instructions
only approximate the result, and the approximation may differ between CPUs.
When results differ between machines running the same Flash Player version, an
instruction like that is a likely cause.

Similarly, fused multiply-add (rounding $a \cdot b + c$ once) and x87 extended
precision (keeping intermediate values in 80-bit registers) can make the same
code round differently depending on how it was compiled.
