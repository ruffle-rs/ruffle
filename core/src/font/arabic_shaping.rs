//! Display-time Arabic shaping and bidirectional ordering for device text.
//!
//! Ruffle draws text one character at a time, in logical order, and asks the font for a glyph per
//! `char`. That yields isolated Arabic letters laid out left to right. This module computes, for a
//! run of text, which character to draw for each position (the contextual presentation form) and in
//! which order to walk the positions (visual order), so the existing per-glyph pipeline shows
//! connected, correctly ordered text.
//!
//! Scope: display only. Indices handed back are always indices into the *logical* text, so caret,
//! selection and hit testing keep working on logical positions; only the drawing order changes.
//! Each line is resolved at one embedding level: weak types (W1-W7), paired brackets (N0), neutral
//! runs (N1-N2), implicit levels (I1-I2), trailing whitespace (L1), mirrored glyphs (L4) and visual
//! reordering (L2).
//! Not handled: explicit bidi controls (LRE/RLE/PDF and the isolates), bracket pairs other than
//! `()`, `[]`, `{}` and `«»`, mark positioning, and line breaking in visual order (the caller lays
//! out one line at a time).

/// Isolated, final, initial, medial forms of dual-joining letters, sorted by code point.
const DUAL: &[(u32, [u32; 4])] = &[
    (0x0626, [0xFE89, 0xFE8A, 0xFE8B, 0xFE8C]),
    (0x0628, [0xFE8F, 0xFE90, 0xFE91, 0xFE92]),
    (0x062A, [0xFE95, 0xFE96, 0xFE97, 0xFE98]),
    (0x062B, [0xFE99, 0xFE9A, 0xFE9B, 0xFE9C]),
    (0x062C, [0xFE9D, 0xFE9E, 0xFE9F, 0xFEA0]),
    (0x062D, [0xFEA1, 0xFEA2, 0xFEA3, 0xFEA4]),
    (0x062E, [0xFEA5, 0xFEA6, 0xFEA7, 0xFEA8]),
    (0x0633, [0xFEB1, 0xFEB2, 0xFEB3, 0xFEB4]),
    (0x0634, [0xFEB5, 0xFEB6, 0xFEB7, 0xFEB8]),
    (0x0635, [0xFEB9, 0xFEBA, 0xFEBB, 0xFEBC]),
    (0x0636, [0xFEBD, 0xFEBE, 0xFEBF, 0xFEC0]),
    (0x0637, [0xFEC1, 0xFEC2, 0xFEC3, 0xFEC4]),
    (0x0638, [0xFEC5, 0xFEC6, 0xFEC7, 0xFEC8]),
    (0x0639, [0xFEC9, 0xFECA, 0xFECB, 0xFECC]),
    (0x063A, [0xFECD, 0xFECE, 0xFECF, 0xFED0]),
    (0x0641, [0xFED1, 0xFED2, 0xFED3, 0xFED4]),
    (0x0642, [0xFED5, 0xFED6, 0xFED7, 0xFED8]),
    (0x0643, [0xFED9, 0xFEDA, 0xFEDB, 0xFEDC]),
    (0x0644, [0xFEDD, 0xFEDE, 0xFEDF, 0xFEE0]),
    (0x0645, [0xFEE1, 0xFEE2, 0xFEE3, 0xFEE4]),
    (0x0646, [0xFEE5, 0xFEE6, 0xFEE7, 0xFEE8]),
    (0x0647, [0xFEE9, 0xFEEA, 0xFEEB, 0xFEEC]),
    // U+0649 ALEF MAKSURA is dual-joining: its initial and medial forms are U+FBE8/U+FBE9, not
    // absent, so a following letter still joins to it.
    (0x0649, [0xFEEF, 0xFEF0, 0xFBE8, 0xFBE9]),
    (0x064A, [0xFEF1, 0xFEF2, 0xFEF3, 0xFEF4]),
    (0x067E, [0xFB56, 0xFB57, 0xFB58, 0xFB59]),
    (0x0686, [0xFB7A, 0xFB7B, 0xFB7C, 0xFB7D]),
    (0x06A9, [0xFB8E, 0xFB8F, 0xFB90, 0xFB91]),
    (0x06AF, [0xFB92, 0xFB93, 0xFB94, 0xFB95]),
    (0x06CC, [0xFBFC, 0xFBFD, 0xFBFE, 0xFBFF]),
];

/// Isolated and final forms of right-joining letters, sorted by code point.
const RIGHT: &[(u32, [u32; 2])] = &[
    (0x0622, [0xFE81, 0xFE82]),
    (0x0623, [0xFE83, 0xFE84]),
    (0x0624, [0xFE85, 0xFE86]),
    (0x0625, [0xFE87, 0xFE88]),
    (0x0627, [0xFE8D, 0xFE8E]),
    (0x0629, [0xFE93, 0xFE94]),
    (0x062F, [0xFEA9, 0xFEAA]),
    (0x0630, [0xFEAB, 0xFEAC]),
    (0x0631, [0xFEAD, 0xFEAE]),
    (0x0632, [0xFEAF, 0xFEB0]),
    (0x0648, [0xFEED, 0xFEEE]),
    (0x0698, [0xFB8A, 0xFB8B]),
];

/// Lam followed by one of these alefs becomes a single ligature glyph (isolated, final).
const LAM_ALEF: &[(u32, [u32; 2])] = &[
    (0x0622, [0xFEF5, 0xFEF6]),
    (0x0623, [0xFEF7, 0xFEF8]),
    (0x0625, [0xFEF9, 0xFEFA]),
    (0x0627, [0xFEFB, 0xFEFC]),
];

const LAM: u32 = 0x0644;
const TATWEEL: u32 = 0x0640;
const HAMZA: u32 = 0x0621;
const HAMZA_ISOLATED: u32 = 0xFE80;

/// The result of shaping a piece of text, indexed by logical character position.
#[derive(Debug, PartialEq, Eq)]
pub struct DisplayText {
    /// The character to draw for each logical position. `None` means the character was merged into
    /// its neighbour (second half of a lam-alef ligature) and takes no space.
    pub glyph_chars: Vec<Option<char>>,
    /// Logical positions in the order they are drawn, left to right.
    pub visual_order: Vec<usize>,
}

fn find<const N: usize>(table: &[(u32, [u32; N])], c: u32) -> Option<&[u32; N]> {
    table
        .binary_search_by_key(&c, |e| e.0)
        .ok()
        .map(|i| &table[i].1)
}

fn is_mark(c: u32) -> bool {
    matches!(c,
        0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06E7 | 0x06E8 | 0x06EA..=0x06ED)
}

fn is_presentation_form(c: u32) -> bool {
    matches!(c, 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

/// Whether the character is a strong right-to-left letter (Arabic letters, Hebrew letters).
pub(super) fn is_rtl_letter(c: char) -> bool {
    let c = c as u32;
    match c {
        0x0660..=0x0669 | 0x06F0..=0x06F9 | 0x060C | 0x066A..=0x066C => false,
        _ if is_mark(c) => false,
        0x0600..=0x06FF | 0x0750..=0x077F | 0x05D0..=0x05EA => true,
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bidi {
    L,
    R,
    AL,
    EN,
    AN,
    ES,
    ET,
    CS,
    #[allow(clippy::upper_case_acronyms)]
    NSM,
    WS,
    ON,
}

fn bidi_class(ch: char) -> Bidi {
    let c = ch as u32;
    if is_mark(c) {
        return Bidi::NSM;
    }
    match c {
        0x0660..=0x0669 | 0x066B | 0x066C => return Bidi::AN,
        0x06F0..=0x06F9 => return Bidi::EN,
        0x05D0..=0x05EA => return Bidi::R,
        0x060C => return Bidi::CS,
        0x066A => return Bidi::ET,
        0x0600..=0x07BF | 0x08A0..=0x08FF => return Bidi::AL,
        _ => {}
    }
    match ch {
        '0'..='9' => Bidi::EN,
        '+' | '-' => Bidi::ES,
        ',' | '.' | '/' | ':' => Bidi::CS,
        '#' | '$' | '%' | '\u{a2}' | '\u{a3}' | '\u{a5}' | '\u{b0}' | '\u{2030}' => Bidi::ET,
        ' ' | '\t' | '\u{a0}' | '\u{3000}' => Bidi::WS,
        c if c.is_alphabetic() => Bidi::L,
        _ => Bidi::ON,
    }
}

fn mirror(c: char) -> Option<char> {
    Some(match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '\u{ab}' => '\u{bb}',
        '\u{bb}' => '\u{ab}',
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Join {
    /// Joins on both sides (dual-joining letters, tatweel).
    Dual,
    /// Joins only to the previous letter.
    Right,
    /// Does not join.
    None,
}

/// A base character with the combining marks that follow it, as logical positions.
struct Cluster {
    /// Logical positions, base first.
    idx: Vec<usize>,
    /// For a lam-alef ligature: the alef's logical position.
    ligature_alef: Option<usize>,
}

/// Shape `text` for left-to-right drawing. Returns `None` when there is nothing to do: no Arabic or
/// Hebrew letter, or the text already contains presentation forms (so shaping twice is harmless).
pub fn shape_for_display(text: &[char]) -> Option<DisplayText> {
    if !text.iter().any(|&c| is_rtl_letter(c)) {
        return None;
    }
    if text.iter().any(|&c| is_presentation_form(c as u32)) {
        return None;
    }
    let mut glyph_chars: Vec<Option<char>> = text.iter().map(|&c| Some(c)).collect();
    let mut visual_order = Vec::with_capacity(text.len());

    // Paragraphs are separated by line breaks and reordered independently.
    let mut start = 0;
    while start <= text.len() {
        let end = text[start..]
            .iter()
            .position(|&c| c == '\n' || c == '\r')
            .map_or(text.len(), |p| start + p);
        shape_paragraph(text, start, end, &mut glyph_chars, &mut visual_order);
        if end < text.len() {
            visual_order.push(end);
        }
        start = end + 1;
    }
    Some(DisplayText {
        glyph_chars,
        visual_order,
    })
}

fn join_kind(text: &[char], c: &Cluster) -> Join {
    if c.ligature_alef.is_some() {
        return Join::Right;
    }
    let o = text[c.idx[0]] as u32;
    if o == TATWEEL || find(DUAL, o).is_some() {
        Join::Dual
    } else if find(RIGHT, o).is_some() {
        Join::Right
    } else {
        Join::None
    }
}

/// Paired brackets that take part in N0, as (opening, closing).
///
/// `<` and `>` are deliberately absent: Unicode does not give them a `Bidi_Paired_Bracket` (they
/// are mirrored by `Bidi_Mirroring_Glyph`, not paired), so they keep the N1/N2 behaviour.
/// Brackets outside this table are not paired either.
const BRACKET_PAIRS: &[(char, char)] = &[('(', ')'), ('[', ']'), ('{', '}'), ('\u{ab}', '\u{bb}')];

/// For a bracket character: whether it opens a pair, and the bracket it pairs with.
fn bracket_partner(c: char) -> Option<(bool, char)> {
    BRACKET_PAIRS.iter().find_map(|&(open, close)| {
        if c == open {
            Some((true, close))
        } else if c == close {
            Some((false, open))
        } else {
            None
        }
    })
}

/// BD16: the bracket pairs of a line as (opening, closing) cluster indices, in the logical order of
/// their opening brackets.
fn bracket_pairs(text: &[char], clusters: &[Cluster]) -> Vec<(usize, usize)> {
    // BD16 stops pairing once the stack is 63 deep.
    const MAX_DEPTH: usize = 63;
    // (cluster index, the closing bracket that opening bracket is waiting for)
    let mut stack: Vec<(usize, char)> = Vec::new();
    let mut pairs = Vec::new();
    for (k, cluster) in clusters.iter().enumerate() {
        let c = text[cluster.idx[0]];
        let Some((is_open, partner)) = bracket_partner(c) else {
            continue;
        };
        if is_open {
            if stack.len() == MAX_DEPTH {
                break;
            }
            stack.push((k, partner));
        } else if let Some(pos) = stack.iter().rposition(|&(_, wanted)| wanted == c) {
            // A closing bracket pairs with the nearest unmatched opening bracket of its own kind;
            // anything opened after that one stays unmatched.
            pairs.push((stack[pos].0, k));
            stack.truncate(pos);
        }
    }
    pairs.sort_unstable();
    pairs
}

/// The strong direction a resolved type carries for N0: L and R are themselves, and EN and AN
/// count as R, as N0 requires. Everything else is not strong.
fn strong_direction(b: Bidi) -> Option<Bidi> {
    match b {
        Bidi::L => Some(Bidi::L),
        Bidi::R | Bidi::EN | Bidi::AN => Some(Bidi::R),
        _ => None,
    }
}

/// UAX #9 N0: both brackets of a pair take one direction, so they mirror and reorder together
/// instead of being resolved as two independent neutrals.
///
/// `embedding` is the embedding direction. This module resolves a line at a single level, so the
/// paragraph direction doubles as the embedding direction. A mark that follows a bracket shares its
/// cluster, so it takes the bracket's resolved direction with it (N0's NSM rule).
fn resolve_bracket_pairs(text: &[char], clusters: &[Cluster], embedding: Bidi, t: &mut [Bidi]) {
    for (open, close) in bracket_pairs(text, clusters) {
        let mut matching_inside = false;
        let mut opposite_inside = false;
        for &b in &t[open + 1..close] {
            match strong_direction(b) {
                Some(d) if d == embedding => matching_inside = true,
                Some(_) => opposite_inside = true,
                None => {}
            }
        }
        let resolved = if matching_inside {
            // N0 1: a strong type matching the embedding direction settles the pair.
            Some(embedding)
        } else if opposite_inside {
            // N0 2: everything strong inside is opposite the embedding direction, so the pair
            // follows the established context: the first strong type before the opening bracket,
            // sos if there is none. That context is one of the two directions, and N0 sets the
            // pair to it either way (to the context itself when it is opposite, and to the
            // embedding direction when it is not), so it is simply the context.
            Some(
                t[..open]
                    .iter()
                    .rev()
                    .find_map(|&b| strong_direction(b))
                    .unwrap_or(embedding),
            )
        } else {
            // N0 3: nothing strong inside. Leave the pair to N1 and N2, which resolve both
            // brackets to the same level anyway.
            None
        };
        if let Some(direction) = resolved {
            t[open] = direction;
            t[close] = direction;
        }
    }
}

fn shape_paragraph(
    text: &[char],
    start: usize,
    end: usize,
    glyph_chars: &mut [Option<char>],
    visual_order: &mut Vec<usize>,
) {
    if start >= end {
        return;
    }
    // Clusters: base plus following marks; lam+alef merged.
    let mut clusters: Vec<Cluster> = Vec::new();
    for (i, &ch) in text[start..end].iter().enumerate() {
        let i = start + i;
        if is_mark(ch as u32) && !clusters.is_empty() {
            clusters.last_mut().unwrap().idx.push(i);
        } else {
            clusters.push(Cluster {
                idx: vec![i],
                ligature_alef: None,
            });
        }
    }
    let mut merged: Vec<Cluster> = Vec::with_capacity(clusters.len());
    let mut it = clusters.into_iter().peekable();
    while let Some(mut c) = it.next() {
        // A lam ligates with a following alef even when harakat sit between them; the marks
        // travel with the ligature.
        let is_lam = text[c.idx[0]] as u32 == LAM;
        if is_lam
            && let Some(next) = it.peek()
            && find(LAM_ALEF, text[next.idx[0]] as u32).is_some()
        {
            let alef = it.next().unwrap();
            c.ligature_alef = Some(alef.idx[0]);
            c.idx.extend(alef.idx);
        }
        merged.push(c);
    }
    let clusters = merged;
    let n = clusters.len();

    // Contextual forms.
    for k in 0..n {
        let c = &clusters[k];
        let kind = join_kind(text, c);
        let base = c.idx[0];
        let o = text[base] as u32;
        if kind == Join::None {
            if o == HAMZA {
                glyph_chars[base] = char::from_u32(HAMZA_ISOLATED);
            }
            continue;
        }
        let prev_joins = k > 0 && join_kind(text, &clusters[k - 1]) == Join::Dual;
        let next_accepts = k + 1 < n && join_kind(text, &clusters[k + 1]) != Join::None;
        if let Some(alef) = c.ligature_alef {
            let forms = find(LAM_ALEF, text[alef] as u32).unwrap();
            glyph_chars[base] = char::from_u32(forms[usize::from(prev_joins)]);
            glyph_chars[alef] = None;
            continue;
        }
        if o == TATWEEL {
            continue;
        }
        let shaped = if let Some(f) = find(DUAL, o) {
            match (prev_joins, next_accepts) {
                (true, true) => f[3],
                (true, false) => f[1],
                (false, true) => f[2],
                (false, false) => f[0],
            }
        } else {
            find(RIGHT, o).unwrap()[usize::from(prev_joins)]
        };
        glyph_chars[base] = char::from_u32(shaped);
    }

    // Bidi.
    let mut t: Vec<Bidi> = clusters
        .iter()
        .map(|c| bidi_class(text[c.idx[0]]))
        .collect();
    let base_rtl = t
        .iter()
        .find_map(|&b| match b {
            Bidi::R | Bidi::AL => Some(true),
            Bidi::L => Some(false),
            _ => None,
        })
        .unwrap_or(false);
    let sos = if base_rtl { Bidi::R } else { Bidi::L };
    // W1
    let mut prev = sos;
    for x in t.iter_mut() {
        if *x == Bidi::NSM {
            *x = prev;
        }
        prev = *x;
    }
    // W2
    let mut last = sos;
    for x in t.iter_mut() {
        match *x {
            Bidi::L | Bidi::R | Bidi::AL => last = *x,
            Bidi::EN if last == Bidi::AL => *x = Bidi::AN,
            _ => {}
        }
    }
    // W3
    for x in t.iter_mut() {
        if *x == Bidi::AL {
            *x = Bidi::R;
        }
    }
    // W4
    for i in 1..n.saturating_sub(1) {
        if t[i] == Bidi::ES && t[i - 1] == Bidi::EN && t[i + 1] == Bidi::EN {
            t[i] = Bidi::EN;
        } else if t[i] == Bidi::CS
            && t[i - 1] == t[i + 1]
            && matches!(t[i - 1], Bidi::EN | Bidi::AN)
        {
            t[i] = t[i - 1];
        }
    }
    // W5
    let mut i = 0;
    while i < n {
        if t[i] == Bidi::ET {
            let mut j = i;
            while j < n && t[j] == Bidi::ET {
                j += 1;
            }
            if (i > 0 && t[i - 1] == Bidi::EN) || (j < n && t[j] == Bidi::EN) {
                t[i..j].fill(Bidi::EN);
            }
            i = j;
        } else {
            i += 1;
        }
    }
    // W6
    for x in t.iter_mut() {
        if matches!(*x, Bidi::ES | Bidi::ET | Bidi::CS) {
            *x = Bidi::ON;
        }
    }
    // W7
    let mut last = sos;
    for x in t.iter_mut() {
        match *x {
            Bidi::L | Bidi::R => last = *x,
            Bidi::EN if last == Bidi::L => *x = Bidi::L,
            _ => {}
        }
    }
    // N0
    resolve_bracket_pairs(text, &clusters, sos, &mut t);
    // N1, N2
    let strongish = |b: Bidi| match b {
        Bidi::R | Bidi::EN | Bidi::AN => Some(Bidi::R),
        Bidi::L => Some(Bidi::L),
        _ => None,
    };
    let embedding = sos;
    let mut i = 0;
    while i < n {
        if matches!(t[i], Bidi::WS | Bidi::ON) {
            let mut j = i;
            while j < n && matches!(t[j], Bidi::WS | Bidi::ON) {
                j += 1;
            }
            let before = if i > 0 {
                strongish(t[i - 1])
            } else {
                strongish(sos)
            };
            let after = if j < n {
                strongish(t[j])
            } else {
                strongish(sos)
            };
            let d = match (before, after) {
                (Some(a), Some(b)) if a == b => a,
                _ => embedding,
            };
            t[i..j].fill(d);
            i = j;
        } else {
            i += 1;
        }
    }
    // I1, I2
    let mut levels: Vec<u8> = t
        .iter()
        .map(|&b| {
            if !base_rtl {
                match b {
                    Bidi::L => 0,
                    Bidi::R => 1,
                    _ => 2,
                }
            } else if b == Bidi::R {
                1
            } else {
                2
            }
        })
        .collect();
    // L1: trailing whitespace sits at the paragraph level, so it stays at the visual end of the line
    // instead of being pulled into the last run. The original types are used here, not the resolved
    // ones; `\t` is classified as whitespace above, which is where L1 puts segment separators too.
    // At a single embedding level, N1 and N2 already resolve a trailing whitespace run to the
    // embedding direction, so this reset reproduces their result instead of changing it. It is kept
    // explicit so the guarantee does not depend on that coincidence.
    let paragraph_level = if base_rtl { 1 } else { 0 };
    let mut end = n;
    while end > 0 && bidi_class(text[clusters[end - 1].idx[0]]) == Bidi::WS {
        end -= 1;
    }
    levels[end..].fill(paragraph_level);
    // L4: mirrored characters at odd levels.
    for (k, c) in clusters.iter().enumerate() {
        if levels[k] % 2 == 1 {
            let base = c.idx[0];
            if let Some(m) = mirror(text[base]) {
                glyph_chars[base] = Some(m);
            }
        }
    }
    // L2: reverse runs from the highest level down to the lowest odd level.
    let mut order: Vec<usize> = (0..n).collect();
    let highest = levels.iter().copied().max().unwrap_or(0);
    if let Some(lowest_odd) = levels.iter().copied().filter(|l| l % 2 == 1).min() {
        for level in (lowest_odd..=highest).rev() {
            let mut i = 0;
            while i < n {
                if levels[order[i]] >= level {
                    let mut j = i;
                    while j < n && levels[order[j]] >= level {
                        j += 1;
                    }
                    order[i..j].reverse();
                    i = j;
                } else {
                    i += 1;
                }
            }
        }
    }
    for k in order {
        let c = &clusters[k];
        if levels[k] % 2 == 1 {
            // Right-to-left run: the pipeline advances x after every glyph, and a mark has no
            // advance of its own, so a mark drawn after its base would land on the neighbouring
            // letter. Draw the marks first, in reverse logical order, then the base on top.
            visual_order.extend(c.idx[1..].iter().rev());
            visual_order.push(c.idx[0]);
        } else {
            visual_order.extend_from_slice(&c.idx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the glyph pipeline ends up drawing, left to right.
    fn drawn(text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        match shape_for_display(&chars) {
            None => text.to_string(),
            Some(d) => d
                .visual_order
                .iter()
                .filter_map(|&i| d.glyph_chars[i])
                .collect(),
        }
    }

    const CASES: &[(&str, &str, &str)] = &[
        ("isolated beh", "\u{628}", "\u{fe8f}"),
        ("beh+alef", "\u{628}\u{627}", "\u{fe8e}\u{fe91}"),
        (
            "salam (lam-alef mid)",
            "\u{633}\u{644}\u{627}\u{645}",
            "\u{fee1}\u{fefc}\u{feb3}",
        ),
        (
            "muhammad",
            "\u{645}\u{62d}\u{645}\u{62f}",
            "\u{feaa}\u{fee4}\u{fea4}\u{fee3}",
        ),
        (
            "kitab (alef breaks join)",
            "\u{643}\u{62a}\u{627}\u{628}",
            "\u{fe8f}\u{fe8e}\u{fe98}\u{fedb}",
        ),
        (
            "allah",
            "\u{627}\u{644}\u{644}\u{647}",
            "\u{feea}\u{fee0}\u{fedf}\u{fe8d}",
        ),
        ("lam-alef alone", "\u{644}\u{627}", "\u{fefb}"),
        ("lam-alef hamza above", "\u{644}\u{623}", "\u{fef7}"),
        (
            "beh+lam-alef (final lig)",
            "\u{628}\u{644}\u{627}",
            "\u{fefc}\u{fe91}",
        ),
        (
            "waw dal (right-joiners)",
            "\u{648}\u{644}\u{62f}",
            "\u{feaa}\u{fedf}\u{feed}",
        ),
        (
            "tatweel joins both",
            "\u{643}\u{640}\u{645}",
            "\u{fee2}\u{640}\u{fedb}",
        ),
        (
            // Marks are drawn before their base in a right-to-left run, in reverse logical order,
            // so each one lands on its own letter instead of the next one.
            "diacritics stay on base",
            "\u{645}\u{64f}\u{62d}\u{64e}\u{645}\u{651}\u{64e}\u{62f}",
            "\u{feaa}\u{64e}\u{651}\u{fee4}\u{64e}\u{fea4}\u{64f}\u{fee3}",
        ),
        (
            "alef maksura joins the following letter",
            "\u{645}\u{649}\u{646}",
            "\u{fee6}\u{fbe9}\u{fee3}",
        ),
        ("alef maksura alone", "\u{649}", "\u{feef}"),
        ("alef maksura final", "\u{645}\u{649}", "\u{fef0}\u{fee3}"),
        (
            "lam-alef ligature keeps its harakat",
            "\u{644}\u{64e}\u{627}",
            "\u{64e}\u{fefb}",
        ),
        (
            "lam-alef ligature keeps shadda and fatha",
            "\u{644}\u{651}\u{64e}\u{627}",
            "\u{64e}\u{651}\u{fefb}",
        ),
        (
            "mark drawn before its base",
            "\u{628}\u{64e}",
            "\u{64e}\u{fe8f}",
        ),
        (
            "shadda before fatha keeps logical order reversed",
            "\u{628}\u{651}\u{64e}",
            "\u{64e}\u{651}\u{fe8f}",
        ),
        (
            "hebrew is reordered",
            "\u{5d0}\u{5d1}\u{5d2}",
            "\u{5d2}\u{5d1}\u{5d0}",
        ),
        (
            // No strong character, so the run takes the reference's left-to-right base and the
            // two neutrals stay in one level-2 run, which is reversed as a block.
            "punctuation only keeps one neutral run",
            "\u{61f}\u{60c}",
            "\u{60c}\u{61f}",
        ),
        (
            "arabic-indic digits only (unchanged)",
            "\u{663}\u{664}\u{665}",
            "\u{663}\u{664}\u{665}",
        ),
        (
            "arabic word + indic digits",
            "\u{639}\u{645}\u{631} \u{662}\u{665}",
            "\u{662}\u{665} \u{feae}\u{fee4}\u{fecb}",
        ),
        (
            "arabic then latin",
            "\u{645}\u{631}\u{62d}\u{628}\u{627} Hello",
            "Hello \u{fe8e}\u{fe92}\u{fea3}\u{feae}\u{fee3}",
        ),
        (
            "latin first, arabic after",
            "Level \u{645}\u{631}\u{62d}\u{628}\u{627}",
            "Level \u{fe8e}\u{fe92}\u{fea3}\u{feae}\u{fee3}",
        ),
        (
            "arabic + european digits",
            "\u{631}\u{628}\u{62d} 100",
            "100 \u{fea2}\u{fe91}\u{fead}",
        ),
        (
            "parentheses mirrored",
            "(\u{645}\u{631}\u{62d}\u{628}\u{627})",
            "(\u{fe8e}\u{fe92}\u{fea3}\u{feae}\u{fee3})",
        ),
        (
            "square brackets mirrored",
            "[\u{645}\u{631}\u{62d}\u{628}\u{627}]",
            "[\u{fe8e}\u{fe92}\u{fea3}\u{feae}\u{fee3}]",
        ),
        ("latin only unchanged", "Hello World 123", "Hello World 123"),
        (
            "cjk unchanged",
            "\u{5b8b}\u{4f53} \u{6d4b}\u{8bd5}",
            "\u{5b8b}\u{4f53} \u{6d4b}\u{8bd5}",
        ),
        ("empty", "", ""),
        (
            "ta marbuta final",
            "\u{645}\u{62f}\u{631}\u{633}\u{629}",
            "\u{fe94}\u{feb3}\u{fead}\u{feaa}\u{fee3}",
        ),
        (
            "yaseen",
            "\u{64a}\u{627}\u{633}\u{64a}\u{646}",
            "\u{fee6}\u{fef4}\u{feb3}\u{fe8e}\u{fef3}",
        ),
        (
            "ila (alef maksura)",
            "\u{625}\u{644}\u{649}",
            "\u{fef0}\u{fedf}\u{fe87}",
        ),
        (
            "al-quwwa",
            "\u{627}\u{644}\u{642}\u{648}\u{629}",
            "\u{fe93}\u{feee}\u{fed8}\u{fedf}\u{fe8d}",
        ),
        ("hamza alone", "\u{621}", "\u{fe80}"),
        (
            "question mark at left",
            "\u{643}\u{64a}\u{641}\u{61f}",
            "\u{61f}\u{fed2}\u{fef4}\u{fedb}",
        ),
        (
            "mixed: ar latin ar",
            "\u{645}\u{631}\u{62d}\u{628}\u{627} Hello \u{628}\u{643}",
            "\u{feda}\u{fe91} Hello \u{fe8e}\u{fe92}\u{fea3}\u{feae}\u{fee3}",
        ),
        (
            "latin+digits then arabic",
            "Lv.15 \u{645}\u{631}\u{62d}\u{628}\u{627}",
            "Lv.15 \u{fe8e}\u{fe92}\u{fea3}\u{feae}\u{fee3}",
        ),
        (
            "colon then number",
            "\u{645}\u{631}\u{62d}\u{628}\u{627}: 5",
            "5 :\u{fe8e}\u{fe92}\u{fea3}\u{feae}\u{fee3}",
        ),
        (
            "percent with number",
            "\u{62e}\u{635}\u{645} 50%",
            "%50 \u{fee2}\u{febc}\u{fea7}",
        ),
        (
            "two lines",
            "\u{645}\u{631}\u{62d}\u{628}\u{627}\nHello",
            "\u{fe8e}\u{fe92}\u{fea3}\u{feae}\u{fee3}\nHello",
        ),
        (
            "already shaped is left alone",
            "\u{fee3}\u{feae}",
            "\u{fee3}\u{feae}",
        ),
        (
            // N0: the enclosed Latin is opposite the embedding direction and the context before
            // the bracket is the embedding direction, so the pair takes the embedding direction,
            // mirrors, and the two reversals leave the Latin reading order intact.
            "brackets around latin in an rtl line",
            "\u{5d0}\u{5d1}\u{5d2} (Hello)",
            "(Hello) \u{5d2}\u{5d1}\u{5d0}",
        ),
        (
            // N0: the established context before the bracket is Latin, so the pair takes Latin and
            // the whole parenthetical stays in visual order.
            "brackets follow a latin context",
            "\u{5d0}\u{5d1}\u{5d2} book (s)",
            "book (s) \u{5d2}\u{5d1}\u{5d0}",
        ),
        (
            // N0: strong text matching the embedding direction inside settles the pair.
            "brackets around rtl text",
            "\u{5d0}\u{5d1}\u{5d2} [\u{5d3}\u{5d4}] \u{5d6}\u{5d7}",
            "\u{5d7}\u{5d6} [\u{5d4}\u{5d3}] \u{5d2}\u{5d1}\u{5d0}",
        ),
        (
            // N0: EN inside counts as R, which matches the embedding direction here.
            "brackets around digits",
            "\u{5d0}\u{5d1}\u{5d2} (123)",
            "(123) \u{5d2}\u{5d1}\u{5d0}",
        ),
        (
            "nested brackets",
            "\u{5d0}\u{5d1}\u{5d2} ([Hello])",
            "([Hello]) \u{5d2}\u{5d1}\u{5d0}",
        ),
        (
            // Unpaired brackets are left to N1 and N2, exactly as before N0 existed.
            // The space and the lone bracket form one neutral run, which takes the embedding
            // direction; after reordering the bracket sits directly after the Latin.
            "unmatched opening bracket",
            "\u{5d0}\u{5d1}\u{5d2} (Hello",
            "Hello) \u{5d2}\u{5d1}\u{5d0}",
        ),
        (
            "unmatched closing bracket",
            "\u{5d0}\u{5d1}\u{5d2} Hello)",
            "(Hello \u{5d2}\u{5d1}\u{5d0}",
        ),
        (
            "arabic word with latin in brackets",
            "\u{645}\u{631}\u{62d}\u{628}\u{627} (Hello)",
            "(Hello) \u{fe8e}\u{fe92}\u{fea3}\u{feae}\u{fee3}",
        ),
        (
            // L1: trailing whitespace stays at the visual end of the line, which for an RTL line is
            // the left.
            "trailing space in an rtl line",
            "\u{5d0}\u{5d1}\u{5d2} ",
            " \u{5d2}\u{5d1}\u{5d0}",
        ),
        (
            "trailing tab in an rtl line",
            "\u{5d0}\u{5d1}\u{5d2}\t",
            "\t\u{5d2}\u{5d1}\u{5d0}",
        ),
        (
            "trailing spaces in an rtl line",
            "\u{5d0}\u{5d1}\u{5d2}  ",
            "  \u{5d2}\u{5d1}\u{5d0}",
        ),
        (
            "trailing space in an ltr line",
            "Hello \u{5d0}\u{5d1}\u{5d2} ",
            "Hello \u{5d2}\u{5d1}\u{5d0} ",
        ),
        (
            "trailing space before a newline",
            "\u{5d0}\u{5d1}\u{5d2} \nHello",
            " \u{5d2}\u{5d1}\u{5d0}\nHello",
        ),
    ];

    #[test]
    fn known_good_strings() {
        for (name, input, expected) in CASES {
            assert_eq!(drawn(input), *expected, "{name}");
        }
    }

    #[test]
    fn shaping_twice_changes_nothing() {
        for (name, input, _) in CASES {
            // Only text whose letters become presentation forms can be checked this way: a
            // reordered Hebrew or punctuation-only string looks exactly like an unshaped one, so
            // shaping it again would reorder it straight back.
            let shapes_letters = input.chars().any(|c| {
                let c = c as u32;
                find(DUAL, c).is_some() || find(RIGHT, c).is_some() || find(LAM_ALEF, c).is_some()
            });
            if !shapes_letters {
                continue;
            }
            let once = drawn(input);
            assert_eq!(drawn(&once), once, "{name}");
        }
    }

    #[test]
    fn logical_indices_are_a_permutation() {
        for (name, input, _) in CASES {
            let chars: Vec<char> = input.chars().collect();
            if let Some(d) = shape_for_display(&chars) {
                let mut seen = d.visual_order.clone();
                seen.sort_unstable();
                assert_eq!(seen, (0..chars.len()).collect::<Vec<_>>(), "{name}");
                assert_eq!(d.glyph_chars.len(), chars.len(), "{name}");
            }
        }
    }
}
