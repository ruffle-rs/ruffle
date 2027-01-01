//! Visual glyph positioning for bidirectional text.

use crate::string::WStr;
use swf::Twips;
use unicode_bidi::{BidiClass, BidiDataSource, Level, utf16::BidiInfo};
use unicode_segmentation::UnicodeSegmentation;

struct ClassicBidiData;

impl BidiDataSource for ClassicBidiData {
    fn bidi_class(&self, c: char) -> BidiClass {
        let class = unicode_bidi::bidi_class(c);

        // Flash treats Arabic-Indic and Extended Arabic-Indic digits
        // as left-to-right boundaries, unlike ASCII digits.
        if matches!(c, '\u{0660}'..='\u{0669}' | '\u{06f0}'..='\u{06f9}') {
            return BidiClass::L;
        }

        // Flash treats supplementary characters and certain neutral symbols
        // as left-to-right boundaries during classic device text rendering.
        if c.len_utf16() == 2
            || (class == BidiClass::ON
                && matches!(c, '\u{2190}'..='\u{21ff}' | '\u{2600}'..='\u{26ff}'))
        {
            BidiClass::L
        } else {
            class
        }
    }
}

pub(super) fn classic_bidi_info(units: &[u16]) -> BidiInfo<'_> {
    BidiInfo::new_with_data_source(&ClassicBidiData, units, Some(Level::ltr()))
}

/// Direction changes used by Flash's classic device text renderer.
///
/// An explicit formatting control begins a new visual run. PDF returns
/// to the default direction rather than restoring a nested direction.
pub(super) fn explicit_rtl_direction(unit: u16) -> Option<bool> {
    match unit {
        0x202B | 0x202E => Some(true),
        0x202A | 0x202C | 0x202D => Some(false),
        _ => None,
    }
}

/// Calculate visual positions without changing logical glyph advances.
pub(super) fn visual_positions_for_render(
    units: &[u16],
    bidi: &BidiInfo<'_>,
    selection_breaks: &[usize],
    advances: &[(usize, Twips)],
) -> Vec<Twips> {
    let mut breaks = selection_breaks.to_vec();

    breaks.extend(
        units
            .iter()
            .enumerate()
            .filter_map(|(index, &unit)| explicit_rtl_direction(unit).is_some().then_some(index)),
    );

    breaks.sort_unstable();
    breaks.dedup();

    if breaks
        .iter()
        .any(|&offset| offset > 0 && offset < units.len())
    {
        visual_glyph_positions_for_runs(units, &breaks, advances)
    } else {
        let paragraph = &bidi.paragraphs[0];
        let levels = bidi.reordered_levels(paragraph, paragraph.range.clone());
        visual_glyph_positions(WStr::from_units(units), &levels, advances)
    }
}

fn visual_glyph_positions_for_runs(
    units: &[u16],
    run_breaks: &[usize],
    advances: &[(usize, Twips)],
) -> Vec<Twips> {
    let mut positions = vec![Twips::ZERO; units.len()];
    let mut start = 0;
    let mut x = Twips::ZERO;
    for end in run_breaks
        .iter()
        .copied()
        .chain(std::iter::once(units.len()))
    {
        if start == end {
            continue;
        }
        let run = &units[start..end];
        let bidi = classic_bidi_info(run);
        let paragraph = &bidi.paragraphs[0];
        let levels = bidi.reordered_levels(paragraph, paragraph.range.clone());
        let first = advances.partition_point(|&(pos, _)| pos < start);
        let last = advances.partition_point(|&(pos, _)| pos < end);
        let run_advances: Vec<_> = advances[first..last]
            .iter()
            .map(|&(pos, advance)| (pos - start, advance))
            .collect();
        let run_positions = visual_glyph_positions(WStr::from_units(run), &levels, &run_advances);
        let run_x = x;
        for &(pos, advance) in &run_advances {
            positions[start + pos] = run_x + run_positions[pos];
            x += advance;
        }
        start = end;
    }
    positions
}

fn visual_glyph_positions(
    text: &WStr,
    levels: &[Level],
    advances: &[(usize, Twips)],
) -> Vec<Twips> {
    // Keep surrogate pairs and combining sequences together when reordering.
    let decoded = text.to_utf8_lossy();
    let mut offset = 0;
    let clusters: Vec<_> = decoded
        .graphemes(true)
        .map(|grapheme| {
            let start = offset;
            offset += grapheme.encode_utf16().count();
            start..offset
        })
        .collect();
    let cluster_levels: Vec<_> = clusters.iter().map(|c| levels[c.start]).collect();
    let visual_order = BidiInfo::reorder_visual(&cluster_levels);
    let mut positions = vec![Twips::ZERO; text.len()];
    let mut visual_x = Twips::ZERO;
    for cluster_index in visual_order {
        let cluster = &clusters[cluster_index];
        let start = advances.partition_point(|&(pos, _)| pos < cluster.start);
        let end = advances.partition_point(|&(pos, _)| pos < cluster.end);
        for &(pos, advance) in &advances[start..end] {
            positions[pos] = visual_x;
            visual_x += advance;
        }
    }
    positions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn positions(text: &str, advances: &[i32]) -> Vec<i32> {
        let units: Vec<_> = text.encode_utf16().collect();
        let text = WStr::from_units(units.as_slice());
        let bidi = classic_bidi_info(&units);
        let paragraph = &bidi.paragraphs[0];
        let levels = bidi.reordered_levels(paragraph, paragraph.range.clone());
        let glyphs: Vec<_> = text
            .char_indices()
            .zip(advances)
            .map(|((pos, _), &advance)| (pos, Twips::new(advance)))
            .collect();
        visual_glyph_positions(text, &levels, &glyphs)
            .into_iter()
            .map(Twips::get)
            .collect()
    }

    #[test]
    fn selection_boundaries_restart_visual_order_without_changing_advances() {
        let units: Vec<_> = "שלום".encode_utf16().collect();
        let advances =
            [(0, 10), (1, 20), (2, 30), (3, 40)].map(|(pos, advance)| (pos, Twips::new(advance)));
        for (breaks, expected) in [
            ([0, 1], [0, 80, 50, 10]),
            ([0, 2], [20, 0, 70, 30]),
            ([1, 3], [0, 40, 10, 60]),
            ([0, 0], [90, 70, 40, 0]),
            ([4, 4], [90, 70, 40, 0]),
        ] {
            let positions: Vec<_> = visual_glyph_positions_for_runs(&units, &breaks, &advances)
                .into_iter()
                .map(Twips::get)
                .collect();
            assert_eq!(positions, expected);
        }
    }

    #[test]
    fn ltr_positions_are_unchanged() {
        assert_eq!(positions("ABC", &[10, 20, 30]), [0, 10, 30]);
    }

    #[test]
    fn rtl_uses_each_glyphs_advance() {
        assert_eq!(positions("שלום", &[10, 20, 30, 40]), [90, 70, 40, 0]);
    }

    #[test]
    fn mixed_text_keeps_digit_order() {
        assert_eq!(
            positions("ABC שלום 123", &[10; 12]),
            [0, 10, 20, 30, 110, 100, 90, 80, 70, 40, 50, 60]
        );
    }

    #[test]
    fn arabic_indic_digits_separate_rtl_runs() {
        for digits in ["\u{0661}\u{0662}\u{0663}", "\u{06f1}\u{06f2}\u{06f3}"] {
            let text = format!("אב 123 {digits}");
            assert_eq!(
                positions(&text, &[10; 10]),
                [50, 40, 30, 0, 10, 20, 60, 70, 80, 90]
            );
        }
    }

    #[test]
    fn ascii_digits_keep_existing_bidi_order() {
        assert_eq!(
            positions("אב 123 456", &[10; 10]),
            [90, 80, 70, 40, 50, 60, 30, 0, 10, 20]
        );
    }

    fn visual_order(text: &str) -> String {
        let units: Vec<_> = text.encode_utf16().collect();
        let bidi = classic_bidi_info(&units);

        let advances: Vec<_> = units
            .iter()
            .enumerate()
            .map(|(pos, &unit)| {
                let advance = if explicit_rtl_direction(unit).is_some() {
                    Twips::ZERO
                } else {
                    Twips::new(10)
                };
                (pos, advance)
            })
            .collect();

        let positions = visual_positions_for_render(&units, &bidi, &[], &advances);

        let mut visible: Vec<_> = units
            .iter()
            .copied()
            .enumerate()
            .filter(|&(_, unit)| explicit_rtl_direction(unit).is_none())
            .collect();

        visible.sort_by_key(|&(pos, _)| positions[pos].get());

        String::from_utf16(
            &visible
                .into_iter()
                .map(|(_, unit)| unit)
                .collect::<Vec<_>>(),
        )
        .unwrap()
    }

    #[test]
    fn nested_rtl_overrides_restart_visual_order() {
        assert_eq!(
            visual_order("A\u{202e}BC\u{202e}123\u{202c}DE\u{202c}Z"),
            "ACB321DEZ"
        );
    }

    #[test]
    fn nested_ltr_embedding_restarts_visual_order() {
        assert_eq!(
            visual_order("A\u{202b}אב\u{202a}XY\u{202c}ג\u{202c}Z"),
            "AבאXYגZ"
        );
    }

    #[test]
    fn combining_sequences_remain_together() {
        assert_eq!(positions("א\u{05b0}ב", &[10, 0, 10]), [10, 20, 0]);
    }

    #[test]
    fn supplementary_characters_separate_rtl_runs() {
        assert_eq!(positions("אב\u{1f600}גד", &[10; 5]), [10, 0, 20, 0, 40, 30]);
    }

    #[test]
    fn neutral_symbols_separate_rtl_runs() {
        for symbol in ['\u{263a}', '\u{2605}', '\u{2665}', '\u{2192}'] {
            let text = format!("אב{symbol}גד");
            assert_eq!(positions(&text, &[10; 5]), [10, 0, 20, 40, 30]);
        }
    }

    #[test]
    fn punctuation_remains_neutral() {
        for symbol in [' ', '!', '-', '+', '.', '\u{00a9}', '\u{20ac}'] {
            let text = format!("אב{symbol}גד");
            assert_eq!(positions(&text, &[10; 5]), [40, 30, 20, 10, 0]);
        }
    }

    #[test]
    fn supplementary_characters_use_utf16_positions() {
        let result = positions("\u{1ee00}א", &[10, 10]);
        assert_eq!(result.len(), 3);
        assert_eq!(result[0], 0);
        assert_eq!(result[2], 10);
    }
}
