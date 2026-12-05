# Reverse Engineering Flash Player

> [!IMPORTANT]
> This guide is not legal advice.
> You are responsible for following the laws
> of your jurisdiction and any license agreements that apply to you, such as
> [Adobe's licenses](https://www.adobe.com/legal/licenses-terms.html).
> The techniques described here are limited to observing, studying, and testing
> how Flash Player functions while loading and running a copy you are entitled
> to use, as permitted by Article 5(3) of the European Union's
> [Directive 2009/24/EC](https://eur-lex.europa.eu/eli/dir/2009/24/oj).

The main goal of Ruffle is to behave like Flash Player, however we cannot use
Flash Player's source code in any way and we cannot decompile it.
That's where the art of reverse engineering comes into play.

Reverse engineering is the process we use for improving our understanding of how
Flash Player works without having access to the source code or assembly, and
instead focusing on observable behaviors.

This guide collects techniques and tips that can help with that.
It won't cover every case: some behaviors are easy to pin down, others need
creativity, and for some there may be no good technique at all.

- [Methodology](methodology.md) -- the general process of reverse engineering
  Flash Player.
- [Floating-point computations](floating-point.md) -- techniques specific to
  floating-point arithmetic.

## Legal requirements

The rules for what sources may be used are described in
[`CONTRIBUTING.md`](../../CONTRIBUTING.md#reverse-engineering-requirements).
In short:

- Observing Flash Player from the outside (traces, rendering, errors, sound,
  network requests) is fine.
- Reading [avmplus](https://github.com/adobe/avmplus), Adobe's open-sourced
  ActionScript Virtual Machine, is fine.
- Decompiling the SWFs you're investigating, e.g. with
  [JPEXS Free Flash Decompiler](https://github.com/jindrapetrik/jpexs-decompiler),
  is fine.
- Decompiling or disassembling Flash Player, Adobe Animate, or any other
  software that doesn't explicitly permit it is not.

If you're unsure whether a source is acceptable, ask in the
[Discord server](https://discord.gg/ruffle).

## Other resources

- The [Ruffle wiki](https://github.com/ruffle-rs/ruffle/wiki/Helpful-Resources)
  contains a lot of helpful resources.
- Many quirks have already been investigated by someone and discussed on
  [Discord](https://discord.gg/ruffle).
