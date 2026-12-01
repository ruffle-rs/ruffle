use crate::font::{EvalParameters, FontLike};
use crate::string::WStr;
use ruffle_wstr::utils::{swf_is_cjk_like, swf_is_closing, swf_is_opening};
use swf::Twips;

use itertools::Itertools;

// FP line wrapping behavior summary.
// NOTE: this is derived from experiment and is not guaranteed to fully match FP.
// SWF >= 8:
// - In ASCII, only allowed wrapping points are after '-' and after (runs of) spaces.
// - Given "aaa    bbb", the splitting (observed by getLineLength()) works as if
//   the text was split into "aaa    " and "bbb",
//   but for the purposes of width measurement, they behave like "aaa" and "    bbb".
//   (this behaves as-if spaces were "collapsed")
// - Break is allowed on any side of CJK characters
// - BUT if CJK has a matching opening/closing character on its side, don't break.
//   the opening/closing character doesn't need to be CJK, can be just '('.
// - Fallback when even 1st slice doesn't fit: break on last fitting char.
// - Final fallback:
//   if nothing fits, fit one character per line (it'll get cut off visually).

// SWF <= 7 differences:
// - Breaks are allowed on both sides of '-'.
// - Any space is a valid break point.
// - Spaces are not collapsed; only the final space of the slice (if present)
//   is dropped for measurements.
//   (this means we can never split "a " apart, since its space never counts)
// - Final fallback:
//   if resulting length has <=1 char, yield entire line without wrapping.

/// Given a line of text, find the first breakpoint within the text.
/// This assumes the input doesn't contain any mandatory breaks (newlines).
///
/// The given `offset` determines the start of the initial line, while the
/// `width` indicates how long the line is supposed to be. Be careful to
/// note that it is possible for this function to return `0`; that
/// indicates that the string itself cannot fit on the line and should
/// break onto the next one.
/// If is_start_of_line, the function is guaranteed to not return 0.
///
/// This function yields `None` if the line is not broken.
pub fn wrap_line<'gc, T: FontLike<'gc>>(
    font: &T,
    text: &WStr,
    params: EvalParameters,
    width: Twips,
    offset: Twips,
    is_start_of_line: bool,
    swf_version: u8,
) -> Option<usize> {
    wrap_line_with_measure(
        text,
        f64::from((width - offset).get()),
        is_start_of_line,
        false,
        swf_version,
        |word| f64::from(font.measure(word, params).get()),
    )
}

/// Find a breakpoint using widths in a single coordinate space.
pub(crate) fn wrap_line_with_measure(
    text: &WStr,
    mut remaining_width: f64,
    mut is_start_of_line: bool,
    continues_first_word: bool,
    swf_version: u8,
    measure: impl Fn(&WStr) -> f64,
) -> Option<usize> {
    let swf8 = swf_version >= 8;

    if text.is_empty() {
        return None;
    }

    if remaining_width < 0.0 {
        if swf8 {
            // If even 1st char doesn't fit, let's write _anything_.
            return Some(1);
        } else {
            // If even 1st char doesn't fit, give up on wrapping.
            return None;
        }
    }

    let mut line_end = 0;

    let allowed_breaks = find_allowed_breaks(text, swf8);

    let mut last_stop = 0;
    for (i, word_end) in allowed_breaks.into_iter().enumerate() {
        let word_start = last_stop;

        let word = &text[word_start..word_end];

        debug_assert!(!word.is_empty());
        if word.is_empty() {
            tracing::error!("Tried to fit an empty span during line breaking");
            continue;
        }

        let trimmed_word = if swf8 {
            // Given "aaa      bbb",
            //  the allowed break "splits" the text to "aaa     " and "bbb".
            //  but we want to measure "aaa", then check if "     bbb" still fits.
            // The way we do it is, when measuring "aaa     ", we pretend it's "aaa"
            //  and when measuring "bbb", we pretend it's "     bbb".
            // So given "a  b ", the checked words are:
            // - word: "a  ", trimmed_word: "a",
            // - word: "  b ", trimmed_word: "  b",
            word.trim_end()
        } else {
            // The swf7 difference is that every space is a break point
            //  and we only trim the final space,
            // So given "a  b ", the checked words are:
            // - word: "a ", trimmed_word: "a",
            // - word: "  ", trimmed_word: " ",
            // - word: " b ", trimmed_word: " b",

            if word.get(word.len() - 1) == Some(b' ' as u16) {
                &word[..word.len() - 1]
            } else {
                word
            }
        };

        let trimmed_word_end = word_start + trimmed_word.len();
        last_stop = trimmed_word_end;

        let word_width = measure(trimmed_word);

        if word_width <= remaining_width {
            //Space remains for our current word, move up the word pointer.
            line_end = word_end;

            is_start_of_line = false;

            remaining_width -= word_width;
        } else {
            if is_start_of_line || (continues_first_word && i == 0) {
                // Break an oversized first word at the last character that fits,
                // even when earlier characters belong to a different format span.

                assert_eq!(i, 0);
                assert_eq!(word_start, 0);

                let mut last_fitting_end = 0;
                for (frag_end, _) in trimmed_word.char_indices() {
                    let width = measure(&trimmed_word[..frag_end]);
                    if width > remaining_width {
                        break;
                    }
                    last_fitting_end = frag_end;
                }
                line_end = last_fitting_end;

                if swf8 {
                    // If even 1st char doesn't fit, let's write _anything_.
                    if is_start_of_line {
                        line_end = line_end.max(1);
                    }
                } else {
                    // If result has <= 1 char, give up on wrapping.
                    if line_end <= 1 {
                        return None;
                    };
                }
            }
            return Some(line_end);
        }
    }

    None
}

/// Find the text indices delimiting (ending) non-breakable spans of text.
// IMO way more readable the way it is rn
#[allow(clippy::if_same_then_else)]
#[allow(clippy::collapsible_if)]
pub(crate) fn find_allowed_breaks(text: &WStr, swf8: bool) -> Vec<usize> {
    // note: FP probably handles bad utf16 in some universal way
    const FALLBACK: char = char::REPLACEMENT_CHARACTER;

    let mut ret = vec![];
    if text.is_empty() {
        return ret;
    };
    for ((_, prev), (i, curr)) in text.char_indices().tuple_windows() {
        let prev = prev.unwrap_or(FALLBACK);
        let curr = curr.unwrap_or(FALLBACK);
        if swf8 && curr == ' ' {
            // in swf>=8, only last space is a break
            continue;
        }
        if prev == ' ' {
            ret.push(i);
        } else if prev == '-' || (!swf8 && curr == '-') {
            ret.push(i);
        } else if swf_is_cjk_like(prev) || swf_is_cjk_like(curr) {
            if !swf_is_opening(prev) && !swf_is_closing(curr) {
                ret.push(i);
            }
        }
    }
    ret.push(text.len());
    ret
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::*;
    use crate::string::WStr;
    use flate2::read::DeflateDecoder;
    use gc_arena::{Mutation, arena::rootless_mutate};
    use std::io::Read;
    use swf::Twips;

    const DEVICE_FONT: &[u8] = include_bytes!("../../assets/notosans.subset.ttf.gz");

    /// Construct eval parameters from their individual parts.
    fn eval_parameters_from_parts(
        height: Twips,
        letter_spacing: Twips,
        kerning: bool,
    ) -> EvalParameters {
        EvalParameters {
            height,
            letter_spacing,
            device_font_scale: 1.0,
            kerning,
            color: swf::Color::BLACK,
        }
    }

    fn with_device_font<F>(callback: F)
    where
        F: for<'gc> FnOnce(&Mutation<'gc>, Font<'gc>),
    {
        rootless_mutate(|mc| {
            let mut data = Vec::new();
            let mut decoder = DeflateDecoder::new(DEVICE_FONT);
            decoder
                .read_to_end(&mut data)
                .expect("default font decompression must succeed");

            let descriptor = FontDescriptor::from_parts("Noto Sans", false, false);
            let device_font =
                Font::from_font_file(mc, descriptor, FontFileData::new(data), 0, FontType::Device)
                    .unwrap();
            callback(mc, device_font);
        })
    }

    #[test]
    fn scaled_device_font_advances_match_effective_font_size() {
        with_device_font(|_, font| {
            let text = WStr::from_units(b"iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii");
            let mut scaled =
                eval_parameters_from_parts(Twips::from_pixels_i32(17), Twips::ZERO, false);
            for scale in [0.9_f64, 1.0, 1.2] {
                scaled.device_font_scale = scale;
                let direct = eval_parameters_from_parts(
                    Twips::from_pixels((17.0 * scale).round()),
                    Twips::ZERO,
                    false,
                );
                let direct_width = font.measure(text, direct).to_pixels();
                let scaled_width = font.measure(text, scaled).to_pixels() * scale;
                assert!((scaled_width - direct_width).abs() <= 0.05);
            }
        });
    }

    #[test]
    fn fractional_device_font_advances_match_effective_font_size() {
        with_device_font(|_, font| {
            let text = WStr::from_units(b"device text");
            for raw_height in [340, 341, 349, 359, 360] {
                let height = Twips::new(raw_height);
                let mut params = eval_parameters_from_parts(height, Twips::ZERO, false);
                for scale in [0.999_f64, 1.0, 1.001, 1.2] {
                    params.device_font_scale = scale;
                    let direct = eval_parameters_from_parts(
                        Twips::from_pixels((height.to_pixels() * scale).round()),
                        Twips::ZERO,
                        false,
                    );
                    let scaled_width = font.measure(text, params).to_pixels() * scale;
                    let direct_width = font.measure(text, direct).to_pixels();
                    assert!((scaled_width - direct_width).abs() <= 0.05);
                }
            }
        });
    }

    #[test]
    fn large_device_font_scale_does_not_overflow_stage_advances() {
        with_device_font(|_, font| {
            let letters = [b'i'; 256];
            let text = WStr::from_units(&letters);
            let mut params =
                eval_parameters_from_parts(Twips::from_pixels_i32(17), Twips::ZERO, false);

            params.device_font_scale = 10_000.0;
            let expected_width = font.measure(text, params).to_pixels();

            params.device_font_scale = 1_000_000.0;
            let width = font.measure(text, params).to_pixels();

            assert!(expected_width > 0.0);
            assert!((width - expected_width).abs() <= 0.05);
        });
    }

    #[test]
    fn wrap_line_no_breakpoint() {
        with_device_font(|_mc, df| {
            let params = eval_parameters_from_parts(Twips::from_pixels(12.0), Twips::ZERO, true);
            let string = WStr::from_units(b"abcdefghijklmnopqrstuv");
            let breakpoint = wrap_line(
                &df,
                string,
                params,
                Twips::from_pixels(200.0),
                Twips::ZERO,
                true,
                // TODO: parametrize tests on swf7/8
                8,
            );

            assert_eq!(None, breakpoint);
        });
    }

    #[test]
    fn wrap_line_breakpoint_every_word() {
        with_device_font(|_mc, df| {
            let params = eval_parameters_from_parts(Twips::from_pixels(12.0), Twips::ZERO, true);
            let string = WStr::from_units(b"abcd efgh ijkl mnop");
            let mut last_bp = 0;
            let breakpoint = wrap_line(
                &df,
                string,
                params,
                Twips::from_pixels(35.0),
                Twips::ZERO,
                true,
                8,
            );

            assert_eq!(Some(5), breakpoint);

            last_bp += breakpoint.unwrap();

            let breakpoint2 = wrap_line(
                &df,
                &string[last_bp..],
                params,
                Twips::from_pixels(35.0),
                Twips::ZERO,
                true,
                8,
            );

            assert_eq!(Some(5), breakpoint2);

            last_bp += breakpoint2.unwrap();

            let breakpoint3 = wrap_line(
                &df,
                &string[last_bp..],
                params,
                Twips::from_pixels(35.0),
                Twips::ZERO,
                true,
                8,
            );

            assert_eq!(Some(5), breakpoint3);

            last_bp += breakpoint3.unwrap();

            let breakpoint4 = wrap_line(
                &df,
                &string[last_bp..],
                params,
                Twips::from_pixels(35.0),
                Twips::ZERO,
                true,
                8,
            );

            assert_eq!(None, breakpoint4);
        });
    }

    #[test]
    fn wrap_line_breakpoint_no_room() {
        with_device_font(|_mc, df| {
            let params = eval_parameters_from_parts(Twips::from_pixels(12.0), Twips::ZERO, true);
            let string = WStr::from_units(b"abcd efgh ijkl mnop");
            let breakpoint = wrap_line(
                &df,
                string,
                params,
                Twips::from_pixels(30.0),
                Twips::from_pixels(29.0),
                false,
                8,
            );

            assert_eq!(Some(0), breakpoint);
        });
    }

    #[test]
    fn wrap_line_breakpoint_irregular_sized_words() {
        with_device_font(|_mc, df| {
            let params = eval_parameters_from_parts(Twips::from_pixels(12.0), Twips::ZERO, true);
            let string = WStr::from_units(b"abcdi j kl mnop q rstuv");
            let mut last_bp = 0;
            let breakpoint = wrap_line(
                &df,
                string,
                params,
                Twips::from_pixels(35.0),
                Twips::ZERO,
                true,
                8,
            );

            assert_eq!(Some(6), breakpoint);

            last_bp += breakpoint.unwrap();

            let breakpoint2 = wrap_line(
                &df,
                &string[last_bp..],
                params,
                Twips::from_pixels(37.0),
                Twips::ZERO,
                true,
                8,
            );

            assert_eq!(Some(5), breakpoint2);

            last_bp += breakpoint2.unwrap();

            let breakpoint3 = wrap_line(
                &df,
                &string[last_bp..],
                params,
                Twips::from_pixels(37.0),
                Twips::ZERO,
                true,
                8,
            );

            assert_eq!(Some(5), breakpoint3);

            last_bp += breakpoint3.unwrap();

            let breakpoint4 = wrap_line(
                &df,
                &string[last_bp..],
                params,
                Twips::from_pixels(37.0),
                Twips::ZERO,
                true,
                8,
            );

            assert_eq!(Some(2), breakpoint4);

            last_bp += breakpoint4.unwrap();

            let breakpoint5 = wrap_line(
                &df,
                &string[last_bp..],
                params,
                Twips::from_pixels(37.0),
                Twips::ZERO,
                true,
                8,
            );

            assert_eq!(None, breakpoint5);
        });
    }
}
