//! Layout box structure
pub mod context;

use crate::drawing::Drawing;
use crate::font::{DefaultFont, EvalParameters, Font, FontLike, FontSet, FontType};
use crate::html::dimensions::{BoxBounds, Position, Size};
use crate::html::layout::context::LayoutContext;
use crate::html::line_wrapping::{find_allowed_breaks, wrap_line_with_measure};
use crate::html::text_format::{FormatSpans, TextFormat, TextSpan};
use crate::html::wrap_line;
use crate::string::WStr;
use crate::tag_utils::SwfMovie;
use gc_arena::Collect;
use std::cmp::{Ordering, max, min};
use std::fmt::{Debug, Formatter};
use std::mem;
use std::ops::Range;
use std::slice::Iter;
use swf::{Rectangle, Twips};

#[derive(Clone)]
pub struct LayoutParams<'gc> {
    pub movie: SwfMovie<'gc>,
    pub is_input: bool,
    pub is_word_wrap: bool,
    pub font_type: FontType,
    pub device_font_scale: f64,
}

/// Accumulates state while incrementally laying out a run of text.
pub struct LayoutBuilder<'a, 'gc> {
    context: &'a mut dyn LayoutContext<'gc>,

    /// The movie this layout context is pulling fonts from.
    movie: SwfMovie<'gc>,

    /// Whether user input is allowed.
    is_input: bool,

    /// Whether word wrap is enabled.
    is_word_wrap: bool,

    /// Type of the font used by the text field.
    font_type: FontType,

    device_font_scale: f64,

    /// The position to put text into.
    ///
    /// We are laying out boxes so that the cursor is at their baseline.
    /// That way, they will be aligned properly when fixing up the line.
    ///
    /// This cursor does not take indents, left margins, or alignment into
    /// account. Its X coordinate is always relative to the start of the
    /// current line, not the left edge of the text field being laid out.
    cursor: Position<Twips>,

    /// Difference between the exact and rounded device-text cursor in stage pixels.
    device_cursor_residual: f64,

    /// The resolved font set to use when measuring text.
    font_set: Option<FontSet<'gc>>,

    /// The underlying bundle of text being formatted.
    text: &'a WStr,

    /// The highest font size observed within the current line.
    max_font_size: Twips,

    /// The highest ascent observed within the current line.
    max_ascent: Twips,

    /// The highest descent observed within the current line.
    max_descent: Twips,

    /// The highest leading observed within the current line.
    max_leading: Twips,

    /// The growing list of layout lines to return when layout has finished.
    lines: Vec<LayoutLine<'gc>>,

    /// A counter used for indexing lines.
    /// Contains the index of the line currently being laid out.
    current_line_index: usize,

    /// A growing list of layout boxes that form the line currently being laid out.
    boxes: Vec<LayoutBox<'gc>>,

    /// The bounds of all laid-out text, excluding margins.
    ///
    /// None indicates that no bounds have yet to be calculated. If the layout
    /// ends without a line having been generated, the default bounding box
    /// should be used.
    bounds: Option<BoxBounds<Twips>>,

    /// Bounds used to calculate text metrics, i.e. its width and height.
    ///
    /// None indicates that no bounds have yet to be calculated. If the layout
    /// ends without a line having been generated, the default bounding box
    /// should be used.
    text_size_bounds: Option<BoxBounds<Twips>>,

    /// Whether we are laying out the first line of a paragraph.
    is_first_line: bool,

    /// Whether we encountered a line break of any kind during layout.
    ///
    /// Flash always applies at least one count of the line leading to the
    /// total text bounds of the laid-out text, even if there are no line
    /// breaks to host that leading. This flags that we need to add leading to
    /// the singular line if we have yet to process a newline.
    has_line_break: bool,

    /// The right margin of the first span in the current line.
    current_line_span: TextSpan,

    /// The total width of the text field being laid out.
    max_bounds: Twips,
}

impl<'a, 'gc> LayoutBuilder<'a, 'gc> {
    fn new(
        context: &'a mut dyn LayoutContext<'gc>,
        params: LayoutParams<'gc>,
        max_bounds: Twips,
        text: &'a WStr,
    ) -> Self {
        Self {
            context,
            movie: params.movie,
            cursor: Default::default(),
            device_cursor_residual: 0.0,
            font_set: None,
            text,
            max_font_size: Default::default(),
            max_ascent: Default::default(),
            max_descent: Default::default(),
            max_leading: Default::default(),
            lines: Vec::new(),
            current_line_index: 0,
            boxes: Vec::new(),
            bounds: None,
            text_size_bounds: None,
            is_first_line: true,
            has_line_break: false,
            current_line_span: Default::default(),
            max_bounds,
            is_input: params.is_input,
            is_word_wrap: params.is_word_wrap,
            font_type: params.font_type,
            device_font_scale: params.device_font_scale,
        }
    }

    fn lay_out_spans(&mut self, fs: &'a FormatSpans) {
        for (span_start, _end, span_text, span) in fs.iter_spans() {
            self.lay_out_span(span_start, span_text, span);
        }
    }

    fn lay_out_span(&mut self, span_start: usize, span_text: &'a WStr, span: &TextSpan) {
        let font_set = self.resolve_font(span);
        self.font_set = Some(font_set);
        self.newspan(span);

        let params = EvalParameters::from_span(span, self.device_font_scale);

        for range in span_text.split_indices([b'\n', b'\r', b'\t']) {
            let slice_start = range.start;
            let text = &span_text[range];

            let delimiter = if slice_start > 0 {
                span_text
                    .get(slice_start - 1)
                    .and_then(|c| u8::try_from(c).ok())
            } else {
                None
            };

            match delimiter {
                Some(b'\n' | b'\r') => self.newline(span_start + slice_start - 1, span, true),
                Some(b'\t') => self.tab(),
                _ => {}
            }

            let start = span_start + slice_start;

            let mut last_breakpoint = 0;

            if self.is_word_wrap {
                let (mut width, mut offset) = self.wrap_dimensions(span);

                loop {
                    let remaining = &text[last_breakpoint..];
                    let breakpoint = if font_set.font_type() == FontType::Device
                        && params.device_font_scale != 1.0
                    {
                        self.wrap_scaled_device_line(
                            font_set,
                            remaining,
                            start + last_breakpoint,
                            params,
                            width,
                            offset,
                        )
                    } else {
                        wrap_line(
                            &font_set,
                            remaining,
                            params,
                            width,
                            offset,
                            self.is_start_of_line(),
                            self.movie.version(),
                        )
                    };
                    let Some(breakpoint) = breakpoint else {
                        break;
                    };

                    let next_breakpoint = last_breakpoint + breakpoint;

                    if breakpoint == 0 {
                        if self.is_start_of_line() {
                            unreachable!(
                                "wrap_line is supposed to return nonzero if is_start_of_line"
                            );
                        }
                        self.newline(start + next_breakpoint, span, false);

                        let next_dim = self.wrap_dimensions(span);

                        width = next_dim.0;
                        offset = next_dim.1;

                        if last_breakpoint >= text.len() {
                            break;
                        } else {
                            continue;
                        }
                    }

                    self.append_text(
                        &text[last_breakpoint..next_breakpoint],
                        start + last_breakpoint,
                        start + next_breakpoint,
                        span,
                    );

                    last_breakpoint = next_breakpoint;
                    if last_breakpoint >= text.len() {
                        break;
                    }

                    self.newline(start + next_breakpoint, span, false);
                    let next_dim = self.wrap_dimensions(span);

                    width = next_dim.0;
                    offset = next_dim.1;
                }
            }

            let span_end = text.len();

            if last_breakpoint < span_end {
                self.append_text(
                    &text[last_breakpoint..span_end],
                    start + last_breakpoint,
                    start + span_end,
                    span,
                );
            }
        }
    }

    fn wrap_scaled_device_line(
        &self,
        font: FontSet<'gc>,
        text: &WStr,
        start: usize,
        params: EvalParameters,
        width: Twips,
        offset: Twips,
    ) -> Option<usize> {
        let scale = params.device_font_scale;
        let cursor = self.cursor.x();
        // Flash rounds the available width in stage pixels before fitting glyphs.
        let stage_width = ((width.to_pixels() - offset.to_pixels() + cursor.to_pixels()) * scale)
            .round_ties_even();
        let stage_cursor = cursor.to_pixels() * scale + self.device_cursor_residual;
        let remaining_width = stage_width - stage_cursor;
        let is_start = self.is_start_of_line();
        if remaining_width < 0.0 && !is_start && !text.is_empty() {
            return Some(0);
        }

        let version = self.movie.version();
        let wrap = |continues_first_word| {
            wrap_line_with_measure(
                text,
                remaining_width,
                is_start,
                continues_first_word,
                version,
                |word| font.evaluate_with_device_positions(word, params, None, |_, _, _, _, _| {}),
            )
        };

        let breakpoint = wrap(false);
        if breakpoint == Some(0) && version >= 8 && self.continues_first_word(start, text) {
            wrap(true)
        } else {
            breakpoint
        }
    }

    fn continues_first_word(&self, start: usize, text: &WStr) -> bool {
        let (Some(first), Some(last)) = (self.boxes.first(), self.boxes.last()) else {
            return false;
        };
        if last.end() != start {
            return false;
        }

        let first_character_end = text
            .char_indices()
            .nth(1)
            .map_or(text.len(), |(index, _)| index);
        let prefix = &self.text[first.start()..start + first_character_end];
        let fragment_start = start - first.start();
        !prefix.char_indices().any(|(_, ch)| matches!(ch, Ok('\t')))
            && !find_allowed_breaks(prefix, true)
                .iter()
                .any(|&index| index <= fragment_start)
    }

    /// Calculate the line-to-line leading present on this line.
    fn line_leading_adjustment(&self) -> Twips {
        // Flash Player ignores font-provided leading.
        Twips::from_pixels(self.current_line_span.leading)
    }

    /// Determine the effective alignment mode for the current line of text.
    ///
    /// This function primarily exists to ensure all bulleted lists are
    /// left-aligned, as no other alignment is respected otherwise.
    fn effective_alignment(&self) -> swf::TextAlign {
        if self.current_line_span.bullet {
            swf::TextAlign::Left
        } else {
            self.current_line_span.align
        }
    }

    /// Apply all indents and alignment to the current line, if necessary.
    ///
    /// The `only_line` parameter should be flagged if this is the only line in
    /// the layout operation (e.g. layout is ending and no newlines have been
    /// encountered yet).
    ///
    /// The `final_line_of_para` parameter should be flagged if this the final
    /// line in the paragraph or layout operation (e.g. it wasn't caused by an
    /// automatic newline and no more text is to be expected).
    ///
    /// The `text` parameter, if provided, consists of the master text slice,
    /// the current read index into that slice, and the current text span we
    /// are formatting. This is for empty line insertion; omitting this
    /// parameter will result in no empty lines being added.
    fn fixup_line(
        &mut self,
        last_line: bool,
        final_line_of_para: bool,
        end: usize,
        span: &TextSpan,
    ) {
        if self.boxes.is_empty() {
            self.append_text(WStr::empty(), end, end, span);
        }
        let first_box = self
            .boxes
            .first()
            .expect("each line must have at least one box");
        let is_line_empty = first_box.start() == end;

        let mut line_size_bounds = None;
        let mut box_count: i32 = 0;
        for linebox in self.boxes.iter_mut() {
            let (text, _tf, font_set, params) =
                linebox.as_renderable_text(self.text).expect("text");

            // Flash ignores trailing spaces when aligning lines, so should we
            if self.movie.version() >= 8 && self.current_line_span.align != swf::TextAlign::Left {
                linebox.bounds = linebox
                    .bounds
                    .with_width(font_set.measure(text.trim_end(), params));
            }

            Self::extend_bounds(&mut line_size_bounds, linebox.bounds);

            box_count += 1;
        }

        let mut line_size_bounds = line_size_bounds.unwrap_or_default();

        let left_adjustment =
            Self::left_alignment_offset(&self.current_line_span, self.is_first_line);
        let right_adjustment = Twips::from_pixels(self.current_line_span.right_margin);

        let misalignment =
            self.max_bounds - left_adjustment - right_adjustment - line_size_bounds.width();
        let align_adjustment = max(
            match self.effective_alignment() {
                swf::TextAlign::Left | swf::TextAlign::Justify => Default::default(),
                swf::TextAlign::Center => (misalignment) / 2,
                swf::TextAlign::Right => misalignment,
            },
            Twips::ZERO,
        );
        let interim_adjustment = max(
            if !final_line_of_para && self.effective_alignment() == swf::TextAlign::Justify {
                misalignment / max(box_count.saturating_sub(1), 1)
            } else {
                Twips::ZERO
            },
            Twips::ZERO,
        );

        if self.current_line_span.bullet && self.is_first_line && box_count > 0 {
            self.append_bullet(&self.current_line_span.clone());
        }

        let baseline_adjustment = self.max_ascent;

        box_count = 0;
        for layout_box in self.boxes.iter_mut() {
            if layout_box.is_text_box() {
                let position = Position::from((
                    left_adjustment + align_adjustment + (interim_adjustment * box_count),
                    baseline_adjustment,
                ));
                layout_box.bounds += position;
            } else if layout_box.is_bullet() {
                let position = Position::from((Twips::ZERO, baseline_adjustment));
                layout_box.bounds += position;
            }

            box_count += 1;
        }

        line_size_bounds +=
            Position::from((left_adjustment + align_adjustment, baseline_adjustment));

        if self.current_line_index == 0 {
            // The very first line always gets the leading.
            line_size_bounds += Size::from((Twips::ZERO, self.max_leading));
        }

        if !self.is_input && is_line_empty && last_line {
            // For non-input fields, skip the last line if it's empty.
            // For input fields, we have to take the empty line into account,
            // otherwise it wouldn't be possible to click there to input text.
        } else {
            Self::extend_bounds(&mut self.text_size_bounds, line_size_bounds);
        }

        self.flush_line(end);
    }

    fn flush_line(&mut self, end: usize) {
        if self.boxes.is_empty() {
            return;
        }

        let mut boxes = mem::take(&mut self.boxes);
        let first_box = boxes.first().unwrap();
        let start = first_box.start();
        let bounds = boxes
            .iter()
            .filter(|b| b.is_text_box())
            .fold(first_box.bounds, |bounds, b| bounds + b.bounds);

        // Update last line's end position to take into account the delimiter.
        // It's easier to do it here, but maybe after some refactors this update
        // will not be needed, and the end position will be calculated correctly.
        if let Some(last_line) = self.lines.last_mut() {
            last_line.end = start;
        }

        if let Some(last_box) = boxes.last_mut() {
            last_box.last_in_line = true;
        }

        self.lines.push(LayoutLine {
            index: self.current_line_index,
            bounds,
            start,
            end,
            boxes,
            ascent: self.max_ascent,
            descent: self.max_descent,
            leading: self.max_leading,
        });
        self.current_line_index += 1;

        // Update layout bounds
        Self::extend_bounds(&mut self.bounds, bounds);
    }

    fn extend_bounds(bounds: &mut Option<BoxBounds<Twips>>, to_extend: BoxBounds<Twips>) {
        if let Some(b) = bounds {
            *b += to_extend;
        } else {
            *bounds = Some(to_extend);
        }
    }

    /// Adjust the text layout cursor down to the next line.
    ///
    /// This function will also adjust any layout boxes on the current line to
    /// their correct alignment and indentation.
    ///
    /// The `text`, `end`, and `span` parameters are for empty line insertion.
    /// `text` should be the text we are laying out, while `end` and `span` are
    /// the current positions into the text and format spans we are laying out.
    ///
    /// The parameter `end_of_para` specifies whether the line was the last line
    /// of the current paragraph (i.e. it contained an explicit newline).
    fn newline(&mut self, end: usize, span: &TextSpan, end_of_para: bool) {
        self.fixup_line(false, end_of_para, end, span);

        self.cursor.set_x(Twips::ZERO);
        self.device_cursor_residual = 0.0;
        self.cursor += (
            Twips::ZERO,
            self.max_ascent + self.max_descent + self.line_leading_adjustment(),
        )
            .into();

        self.is_first_line = end_of_para;
        self.has_line_break = true;

        let font_size = Twips::from_pixels(self.current_line_span.font.size);
        let metrics = self.font_set.unwrap().metrics();
        self.max_font_size = font_size;
        self.max_ascent = metrics.ascent(font_size);
        self.max_descent = metrics.descent(font_size);
        self.max_leading = Twips::from_pixels(span.leading);
    }

    /// Adjust the text layout cursor in response to a tab.
    ///
    /// Tabs can do two separate things in Flash, depending on whether
    /// tab stops have been manually determined. If they have been, then the
    /// text cursor goes to the next closest tab stop that has not yet been
    /// passed, or if no such stop exists, tabs do nothing. If no tab stops
    /// exist, then the cursor is advanced to some position modulo the natural
    /// tab index.
    fn tab(&mut self) {
        let old_x = self.cursor.x();
        if self.current_line_span.tab_stops.is_empty() {
            let modulo_factor = Twips::from_pixels(self.current_line_span.font.size * 2.7);
            let stop_modulo_tab =
                ((self.cursor.x().get() / modulo_factor.get()) + 1) * modulo_factor.get();
            self.cursor.set_x(Twips::new(stop_modulo_tab));
        } else {
            for stop in self.current_line_span.tab_stops.iter() {
                let twips_stop = Twips::from_pixels(*stop);
                if twips_stop > self.cursor.x() {
                    self.cursor.set_x(twips_stop);
                    break;
                }
            }
        }
        if self.cursor.x() != old_x {
            self.device_cursor_residual = 0.0;
        }
    }

    /// Enter a new span.
    fn newspan(&mut self, first_span: &TextSpan) {
        let font_size = Twips::from_pixels(first_span.font.size);
        let metrics = self.font_set.unwrap().metrics();
        let ascent = metrics.ascent(font_size);
        let descent = metrics.descent(font_size);
        let leading = Twips::from_pixels(first_span.leading);
        if self.is_start_of_line() {
            self.current_line_span = first_span.clone();
            self.max_font_size = font_size;
            self.max_ascent = ascent;
            self.max_descent = descent;
            self.max_leading = leading;
        } else {
            self.max_font_size = self.max_font_size.max(font_size);
            self.max_ascent = self.max_ascent.max(ascent);
            self.max_descent = self.max_descent.max(descent);
            self.max_leading = self.max_leading.max(leading);
        }
    }

    fn resolve_font(&mut self, span: &TextSpan) -> FontSet<'gc> {
        fn new_empty_font<'gc>(
            context: &mut dyn LayoutContext<'gc>,
            span: &TextSpan,
            font_type: FontType,
        ) -> FontSet<'gc> {
            let font = Font::empty_font(
                context.gc(),
                &span.font.face.to_utf8_lossy(),
                span.style.bold,
                span.style.italic,
                font_type,
            );
            FontSet::from_one_font(context.gc(), font)
        }

        fn describe_font(span: &TextSpan) -> String {
            let bold_suffix = if span.style.bold { ", bold" } else { "" };
            let italic_suffix = if span.style.italic { ", italic" } else { "" };
            format!(
                "{}{}{}",
                span.font.face.to_utf8_lossy(),
                bold_suffix,
                italic_suffix
            )
        }

        let font_name = span.font.face.to_utf8_lossy();

        // Note that the SWF can still contain a DefineFont tag with no glyphs/layout info in this case (see #451).
        // In an ideal world, device fonts would search for a matching font on the system and render it in some way.
        if self.font_type.is_embedded()
            && let Some(font) = self
                .context
                .get_embedded_font_by_name(
                    &font_name,
                    self.font_type,
                    span.style.bold,
                    span.style.italic,
                    Some(self.movie),
                )
                .filter(|f| f.has_glyphs())
        {
            return FontSet::from_one_font(self.context.gc(), font);
        }
        // TODO: If set to use embedded fonts and we couldn't find any matching font, show nothing
        // However - at time of writing, we don't support DefineFont4. If we matched this behaviour,
        // then a bunch of SWFs would just show no text suddenly.
        // return new_empty_font(self.context, span, self.font_type);

        // Specifying multiple font names is supported only for device fonts.
        let font_names: Vec<&str> = font_name.split(",").collect();
        let is_font_list = font_names.len() > 1;
        for font_name in &font_names {
            // Flash only trims whitespace around commas in a font-family list; a
            // single font name is looked up as-is, so we must not trim it.
            let font_name = if is_font_list {
                font_name.trim()
            } else {
                *font_name
            };

            // Check if the font name is one of the known default fonts.
            if let Some(default_font) = DefaultFont::from_name(font_name) {
                let fonts =
                    self.context
                        .default_font(default_font, span.style.bold, span.style.italic);
                if let Some(font_sort) = FontSet::from_fonts(self.context.gc(), &fonts) {
                    return font_sort;
                } else {
                    let font_desc = describe_font(span);
                    tracing::error!(
                        "Known default device font not found: {font_desc}, text will be missing"
                    );
                    return new_empty_font(self.context, span, self.font_type);
                }
            }

            let fonts = self.context.get_or_sort_device_fonts(
                font_name,
                span.style.bold,
                span.style.italic,
            );
            if let Some(font_sort) = FontSet::from_fonts(self.context.gc(), &fonts) {
                return font_sort;
            }
        }

        // TODO We fall back to the default font based on the first font in the list.
        //   This is mainly to preserve old behavior, that might change when we
        //   implement a proper fallback.
        let font_name = font_names.first().copied().unwrap_or("");

        // TODO: handle multiple fonts for a definition, each covering different sets of glyphs

        // At this point, the font name was neither one of the default
        // fonts nor matched any device font. We explicitly handle some of the
        // well-known aliases for the default fonts for better compatibility
        // with devices that don't have those fonts installed. As a last resort
        // we fall back to using sans (like Flash).
        let default_font = match font_name {
            "Times New Roman" => DefaultFont::Serif,
            "Arial" => DefaultFont::Sans,
            "Consolas" => DefaultFont::Typewriter,
            "Courier" => DefaultFont::Typewriter,
            "Courier New" => DefaultFont::Typewriter,
            "NSimSun" => DefaultFont::Typewriter,
            _ => {
                if font_name.contains("Ming") || font_name.contains('明') {
                    DefaultFont::JapaneseMincho
                } else {
                    DefaultFont::Sans
                }
            }
        };

        let fonts = self
            .context
            .default_font(default_font, span.style.bold, span.style.italic);
        if let Some(font_sort) = FontSet::from_fonts(self.context.gc(), &fonts) {
            font_sort
        } else {
            let font_desc = describe_font(span);
            tracing::error!(
                "Fallback font not found ({default_font:?}) for: {font_desc}, text will be missing"
            );
            new_empty_font(self.context, span, self.font_type)
        }
    }

    /// Append text to the current line of the ongoing layout operation.
    ///
    /// The text given may or may not be separated into fragments, depending on
    /// what the layout calls for.
    fn append_text(&mut self, text: &'a WStr, start: usize, end: usize, span: &TextSpan) {
        let empty = start == end;
        if !empty && self.effective_alignment() == swf::TextAlign::Justify {
            for range in text.split_indices(b' ') {
                let word_start = range.start;
                let word_end = min(range.end + 1, text.len());

                if word_start == word_end {
                    // Do not append empty boxes
                    continue;
                }

                self.append_text_fragment(
                    &text[word_start..word_end],
                    start + word_start,
                    start + word_end,
                    span,
                );
            }
        } else {
            self.append_text_fragment(text, start, end, span);
        }
    }

    /// Append text fragments to the current line of the given layout context.
    ///
    /// This function bypasses the text fragmentation necessary for justify to
    /// work, and it should only be called internally.
    fn append_text_fragment(&mut self, text: &'a WStr, start: usize, end: usize, span: &TextSpan) {
        let font_set = self.font_set.expect("text fragment requires a font");
        let params = EvalParameters::from_span(span, self.device_font_scale);
        let metrics = font_set.metrics();
        let ascent = metrics.ascent(params.height());
        let descent = metrics.descent(params.height());
        let box_origin = self.cursor - (Twips::ZERO, ascent).into();

        let mut new_box = LayoutBox::from_text(text, start, end, font_set, span, params);
        self.device_cursor_residual =
            new_box.apply_device_origin_residual(self.device_cursor_residual);
        let text_width = new_box.text_width();
        new_box.bounds = BoxBounds::from_position_and_size(
            box_origin,
            Size::from((text_width, ascent + descent)),
        );

        self.cursor += (text_width, Twips::ZERO).into();
        self.append_box(new_box);
    }

    /// Append a bullet to the start of the current line.
    ///
    /// The bullet will always be placed at the start of the current line. It
    /// should be appended after line fixup has completed, but before the text
    /// cursor is moved down.
    fn append_bullet(&mut self, span: &TextSpan) {
        let bullet_font = self.resolve_font(span);
        let mut bullet_cursor = self.cursor;

        bullet_cursor.set_x(
            Twips::from_pixels(18.0)
                + Self::left_alignment_offset_without_bullet(span, self.is_first_line),
        );

        let params = EvalParameters::from_span(span, self.device_font_scale);
        let metrics = bullet_font.metrics();
        let ascent = metrics.ascent(params.height());
        let descent = metrics.descent(params.height());
        let bullet = WStr::from_units(&[0x2022u16]);
        let text_width = bullet_font.measure(bullet, params);
        let box_origin = bullet_cursor - (Twips::ZERO, ascent).into();

        let pos = self.last_box_end_position();
        let mut new_bullet = LayoutBox::from_bullet(pos, bullet_font, span, params);
        new_bullet.bounds = BoxBounds::from_position_and_size(
            box_origin,
            Size::from((text_width, ascent + descent)),
        );

        self.append_box(new_bullet);
    }

    fn last_box_end_position(&self) -> usize {
        self.boxes.last().map(|b| b.end()).unwrap_or(0)
    }

    /// Add a box to the current line of text.
    ///
    /// The box should have been positioned according to the current cursor
    /// position. It will be adjusted some time later to properly position it
    /// within the current layout box.
    fn append_box(&mut self, to_append: LayoutBox<'gc>) {
        self.boxes.push(to_append);
    }

    /// Calculate the left-align offset of a given line of text given the span
    /// active at the start of the line and if we're at the start of a
    /// paragraph.
    fn left_alignment_offset_without_bullet(span: &TextSpan, is_first_line: bool) -> Twips {
        if is_first_line {
            Twips::from_pixels(span.left_margin + span.block_indent + span.indent)
        } else {
            Twips::from_pixels(span.left_margin + span.block_indent)
        }
        .max(Twips::ZERO)
    }

    /// Calculate the left-align offset of a given line of text given the span
    /// active at the start of the line and if we're at the start of a
    /// paragraph.
    fn left_alignment_offset(span: &TextSpan, is_first_line: bool) -> Twips {
        if span.bullet {
            if is_first_line {
                Twips::from_pixels(36.0 + span.left_margin + span.block_indent + span.indent)
            } else {
                Twips::from_pixels(36.0 + span.left_margin + span.block_indent)
            }
        } else {
            Self::left_alignment_offset_without_bullet(span, is_first_line)
        }
    }

    /// Calculate the left and right bounds of a wrapping operation based on
    /// the current state of the layout operation.
    ///
    /// This function yields both a remaining line width and an offset into
    /// that line. Those should be passed as the `width` and `offset`
    /// parameters of `Font.wrap_line`.
    ///
    /// Offsets returned by this function should not be considered final;
    fn wrap_dimensions(&self, current_span: &TextSpan) -> (Twips, Twips) {
        let width = self.max_bounds - Twips::from_pixels(self.current_line_span.right_margin);
        let offset = Self::left_alignment_offset(current_span, self.is_first_line);

        (width, offset + self.cursor.x())
    }

    /// Destroy the layout context, returning the newly constructed layout list.
    fn end_layout(mut self, fs: &'a FormatSpans) -> Layout<'gc> {
        let last_span = fs.last_span().expect("At least one span should be present");
        self.fixup_line(true, true, fs.displayed_text().len(), last_span);

        let text_size = self.text_size_bounds.unwrap_or_default();
        Layout {
            bounds: self.bounds.unwrap_or_default(),
            text_size: Size::from((text_size.width(), text_size.height())),
            lines: self.lines,
        }
    }

    fn is_start_of_line(&self) -> bool {
        self.boxes.is_empty()
    }
}

/// Construct a new layout from text spans.
pub fn lower_from_text_spans<'gc>(
    fs: &FormatSpans,
    context: &mut dyn LayoutContext<'gc>,
    params: LayoutParams<'gc>,
    requested_width: Option<Twips>,
) -> Layout<'gc> {
    let requested_width = requested_width.unwrap_or_else(|| {
        // When we don't know the width of the text field, we have to lay out
        // text two times: the first time to calculate the proper width, and
        // the second time to lay out text knowing the proper width.
        let layout = lower_from_text_spans_known_width(fs, context, params.clone(), Twips::ZERO);
        let max_width = layout
            .lines()
            .iter()
            .map(|line| line.bounds().width())
            .max();
        max_width.unwrap_or_default()
    });
    lower_from_text_spans_known_width(fs, context, params, requested_width)
}

fn lower_from_text_spans_known_width<'gc>(
    fs: &FormatSpans,
    context: &mut dyn LayoutContext<'gc>,
    params: LayoutParams<'gc>,
    bounds: Twips,
) -> Layout<'gc> {
    let mut builder = LayoutBuilder::new(context, params, bounds, fs.displayed_text());
    builder.lay_out_spans(fs);
    builder.end_layout(fs)
}

/// A `Layout` represents a fully laid-out text field.
/// It consists of [`LayoutLine`]s.
#[derive(Clone, Debug, Collect, Default)]
#[collect(no_drop)]
pub struct Layout<'gc> {
    #[collect(require_static)]
    bounds: BoxBounds<Twips>,

    #[collect(require_static)]
    text_size: Size<Twips>,

    lines: Vec<LayoutLine<'gc>>,
}

impl<'gc> Layout<'gc> {
    /// Bounds of this layout, i.e. a union of bounds of all layout boxes.
    pub fn bounds(&self) -> BoxBounds<Twips> {
        self.bounds
    }

    /// Text size of this layout.
    pub fn text_size(&self) -> Size<Twips> {
        self.text_size
    }

    pub fn lines(&self) -> &Vec<LayoutLine<'gc>> {
        &self.lines
    }

    pub fn boxes_iter(&self) -> LayoutBoxIter<'_, 'gc> {
        LayoutBoxIter {
            lines_iter: self.lines.iter(),
            boxes_iter: None,
        }
    }

    pub fn find_line_index_by_position(&self, position: usize) -> Option<usize> {
        let result = self.lines.binary_search_by(|probe| {
            if probe.end <= position {
                Ordering::Less
            } else if position < probe.start {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        });
        result.ok()
    }

    /// Returns the index of the line which is
    /// positioned at the given y coordinate.
    ///
    /// If the coordinate is at line leading, the line above is returned.
    /// If the coordinate is above all lines, [`Result::Err`] is returned
    /// with the index of the first line.
    /// If the coordinate is below all lines, [`Result::Err`] is returned
    /// with the index of the last line.
    pub fn find_line_index_by_y(&self, y: Twips) -> Result<usize, usize> {
        let lines_len = self.lines.len();
        if y < Twips::ZERO || lines_len == 0 {
            return Err(0);
        }

        let result = self.lines.binary_search_by(|probe| {
            let bounds = probe.bounds();
            if bounds.extent_y() + probe.leading() <= y {
                Ordering::Less
            } else if y < bounds.offset_y() {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        });
        let line = result.unwrap_or_else(|i| i);
        let max_line = lines_len.saturating_sub(1);
        if line <= max_line {
            Ok(line)
        } else {
            Err(max_line)
        }
    }

    /// Returns char bounds of the given char relative to this layout.
    pub fn char_bounds(&self, position: usize) -> Option<Rectangle<Twips>> {
        let line_index = self.find_line_index_by_position(position)?;
        let line = self.lines.get(line_index)?;
        line.char_bounds(position)
    }
}

/// A `LayoutLine` represents a single line of text.
/// It consists of [`LayoutBox`]es.
#[derive(Clone, Debug, Collect)]
#[collect(no_drop)]
pub struct LayoutLine<'gc> {
    /// Zero-based index of the line in the text.
    #[collect(require_static)]
    index: usize,

    /// Line bounds.
    ///
    /// They represent the area where this line is drawn.
    /// Their height will be equal to the largest character
    /// height (ascent + descent) on this line, leading is not included.
    #[collect(require_static)]
    bounds: BoxBounds<Twips>,

    /// The start position of the line (inclusive).
    start: usize,

    /// The end position of the line (exclusive).
    /// This position includes the line delimiter.
    end: usize,

    /// The highest ascent observed within this line.
    #[collect(require_static)]
    ascent: Twips,

    /// The highest descent observed within this line.
    #[collect(require_static)]
    descent: Twips,

    /// The highest leading observed within this line.
    #[collect(require_static)]
    leading: Twips,

    /// Layout boxes contained within this line.
    boxes: Vec<LayoutBox<'gc>>,
}

impl<'gc> LayoutLine<'gc> {
    pub fn index(&self) -> usize {
        self.index
    }

    pub fn bounds(&self) -> BoxBounds<Twips> {
        self.bounds
    }

    pub fn start(&self) -> usize {
        self.start
    }

    pub fn end(&self) -> usize {
        self.end
    }

    pub fn ascent(&self) -> Twips {
        self.ascent
    }

    pub fn descent(&self) -> Twips {
        self.descent
    }

    pub fn leading(&self) -> Twips {
        self.leading
    }

    pub fn len(&self) -> usize {
        self.end() - self.start()
    }

    pub fn text_range(&self) -> Range<usize> {
        self.start..self.end
    }

    pub fn offset_y(&self) -> Twips {
        self.bounds().offset_y()
    }

    pub fn extent_y(&self) -> Twips {
        self.bounds().extent_y()
    }

    pub fn boxes_iter(&self) -> Iter<'_, LayoutBox<'gc>> {
        self.boxes.iter()
    }

    pub fn find_box_index_by_position(&self, position: usize) -> Option<usize> {
        let result = self.boxes.binary_search_by(|probe| {
            if probe.end() <= position {
                Ordering::Less
            } else if position < probe.start() {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        });
        result.ok()
    }

    /// Returns x-axis char bounds of the given char relative to the whole layout.
    pub fn char_x_bounds(&self, position: usize) -> Option<(Twips, Twips)> {
        self.char_x_bounds_with(position, LayoutBox::char_x_bounds)
    }

    pub fn device_char_x_bounds(&self, position: usize) -> Option<(f64, f64)> {
        self.char_x_bounds_with(position, LayoutBox::device_char_x_bounds)
    }

    fn char_x_bounds_with<T>(
        &self,
        position: usize,
        bounds: impl Fn(&LayoutBox<'gc>, usize) -> Option<(T, T)>,
    ) -> Option<(T, T)> {
        let box_index = self.find_box_index_by_position(position)?;
        let layout_box = self.boxes.get(box_index)?;
        let (start, mut end) = bounds(layout_box, position)?;

        // If we're getting bounds of a space in justified text,
        // we have to take into account that the character is stretched,
        // and its bounds will end where the next character starts.
        // If it's not a space or the text is not justified, it won't change the value.
        // TODO [KJ] We need to test this behavior with letter spacing or kerning enabled.
        if layout_box.end() == position + 1
            && let Some(next_box) = self.boxes.get(box_index + 1)
            && let Some(next_start) = bounds(next_box, position + 1).map(|(s, _)| s)
        {
            end = next_start;
        }

        Some((start, end))
    }

    /// Returns char bounds of the given char relative to the whole layout.
    pub fn char_bounds(&self, position: usize) -> Option<Rectangle<Twips>> {
        let (x_min, x_max) = self.char_x_bounds(position)?;
        let line_bounds = self.bounds();
        Some(Rectangle {
            x_min,
            x_max,
            y_min: line_bounds.offset_y(),
            y_max: line_bounds.extent_y(),
        })
    }
}

/// A `LayoutBox` represents a single content box within a layout.
///
/// The content of each box is determined by [`LayoutContent`].
#[derive(Clone, Debug, Collect)]
#[collect(no_drop)]
pub struct LayoutBox<'gc> {
    /// Outer bounds of this layout box.
    ///
    /// The width of those bounds is equal to the width of the glyphs inside,
    /// whereas the height is equal to the font height (ascent + descent).
    ///
    /// TODO Currently, only text boxes have meaningful bounds.
    #[collect(require_static)]
    bounds: BoxBounds<Twips>,

    /// What content is contained by the content box.
    content: LayoutContent<'gc>,

    last_in_line: bool,
}

/// Represents different content modes of a given `LayoutBox`.
///
/// Currently, a `LayoutBox` can contain `Text`, `Bullet`s, or a `Drawing`.
#[derive(Clone, Collect)]
#[collect(no_drop)]
pub enum LayoutContent<'gc> {
    /// A layout box containing some part of a text span.
    ///
    /// The text is assumed to be pulled from the same `FormatSpans` that
    /// generated this layout box.
    Text {
        /// The start position of the text to render (inclusive).
        start: usize,

        /// The end position of the text to render (exclusive).
        end: usize,

        /// The formatting options for the text box.
        #[collect(require_static)]
        text_format: TextFormat,

        /// The font set that was resolved at the time of layout for this text.
        font_set: FontSet<'gc>,

        /// All parameters used to evaluate the font at the time of layout for
        /// this text.
        #[collect(require_static)]
        params: EvalParameters,

        /// List of end positions (relative to this box) for each character.
        ///
        /// By having this here, we do not have to reevaluate the font
        /// each time we want to get the position of a character,
        /// and we can use this data along with layout box bounds to
        /// calculate character bounds.
        ///
        /// For instance, for the text "hello", this field may contain:
        ///
        /// ```text
        /// [100, 200, 250, 300, 400]
        /// ```
        #[collect(require_static)]
        char_end_pos: Vec<Twips>,

        /// Device glyph endpoints in stage pixels, relative to this box.
        #[collect(require_static)]
        device_end_positions: Option<Vec<f64>>,

        /// Sub-twip offset of the exact box origin in stage pixels.
        device_origin_residual: f64,

        /// Whether this text should be underlined.
        underline: bool,
    },

    /// A layout box containing a bullet.
    ///
    /// This is almost identical to `Text`, but the text contents are assumed
    /// to be U+2022.
    Bullet {
        /// The position of the bullet.
        position: usize,

        /// The formatting options for the text box.
        #[collect(require_static)]
        text_format: TextFormat,

        /// The font set that was resolved at the time of layout for this text.
        font_set: FontSet<'gc>,

        /// All parameters used to evaluate the font at the time of layout for
        /// this text.
        #[collect(require_static)]
        params: EvalParameters,
    },

    /// A layout box containing a drawing.
    ///
    /// The drawing will be rendered with its origin at the position of the
    /// layout box's bounds. The size of those bounds do not affect the
    /// rendering of the drawing.
    Drawing {
        /// The position of the drawing in text.
        position: usize,

        #[collect(require_static)]
        drawing: Drawing,
    },
}

impl Debug for LayoutContent<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            LayoutContent::Text { start, end, .. } => f
                .debug_struct("Text")
                .field("start", start)
                .field("end", end)
                .finish(),
            LayoutContent::Bullet { position, .. } => f
                .debug_struct("Bullet")
                .field("position", position)
                .finish(),
            LayoutContent::Drawing { position, .. } => f
                .debug_struct("Drawing")
                .field("position", position)
                .finish(),
        }
    }
}

impl<'gc> LayoutBox<'gc> {
    /// Construct a text box for a text node.
    pub fn from_text(
        text: &WStr,
        start: usize,
        end: usize,
        font_set: FontSet<'gc>,
        span: &TextSpan,
        params: EvalParameters,
    ) -> Self {
        let mut char_end_pos = Vec::with_capacity(end - start);

        let mut device_end_positions =
            (font_set.font_type() == FontType::Device).then(|| Vec::with_capacity(end - start));
        font_set.evaluate_with_device_positions(
            text,
            params,
            device_end_positions.as_mut(),
            |_, _, _, advance, x| char_end_pos.push(x + advance),
        );

        Self {
            bounds: Default::default(),
            content: LayoutContent::Text {
                start,
                end,
                text_format: span.get_text_format(),
                font_set,
                params,
                char_end_pos,
                device_end_positions,
                device_origin_residual: 0.0,
                underline: span.style.underline,
            },
            last_in_line: false,
        }
    }

    /// Construct a bullet.
    pub fn from_bullet(
        position: usize,
        font_set: FontSet<'gc>,
        span: &TextSpan,
        params: EvalParameters,
    ) -> Self {
        Self {
            bounds: Default::default(),
            content: LayoutContent::Bullet {
                position,
                text_format: span.get_text_format(),
                font_set,
                params,
            },
            last_in_line: false,
        }
    }

    /// Construct a drawing.
    ///
    /// TODO It's currently unused, but will be useful when adding support for
    /// images embedded in HTML.
    #[allow(unused)]
    pub fn from_drawing(position: usize, drawing: Drawing) -> Self {
        Self {
            bounds: Default::default(),
            content: LayoutContent::Drawing { position, drawing },
            last_in_line: false,
        }
    }

    pub fn bounds(&self) -> BoxBounds<Twips> {
        self.bounds
    }

    pub fn content(&self) -> &LayoutContent<'gc> {
        &self.content
    }

    pub fn is_link(&self) -> bool {
        match &self.content {
            LayoutContent::Text {
                text_format: TextFormat { url: Some(url), .. },
                ..
            } => !url.is_empty(),
            LayoutContent::Bullet {
                text_format: TextFormat { url: Some(url), .. },
                ..
            } => !url.is_empty(),
            _ => false,
        }
    }

    /// Returns a reference to the text this box contains, as well as font
    /// rendering parameters, if the layout box has any.
    pub fn as_renderable_text<'a>(
        &self,
        text: &'a WStr,
    ) -> Option<(&'a WStr, &TextFormat, FontSet<'gc>, EvalParameters)> {
        match &self.content {
            LayoutContent::Text {
                start,
                end,
                text_format,
                font_set,
                params,
                ..
            } => Some((text.slice(*start..*end)?, text_format, *font_set, *params)),
            LayoutContent::Bullet {
                text_format,
                font_set,
                params,
                ..
            } => Some((
                WStr::from_units(&[0x2022u16]),
                text_format,
                *font_set,
                *params,
            )),
            LayoutContent::Drawing { .. } => None,
        }
    }

    /// Returns a reference to the drawing this box contains, if it has one.
    pub fn as_renderable_drawing(&self) -> Option<&Drawing> {
        match &self.content {
            LayoutContent::Text { .. } => None,
            LayoutContent::Bullet { .. } => None,
            LayoutContent::Drawing { drawing, .. } => Some(drawing),
        }
    }

    pub fn is_text_box(&self) -> bool {
        matches!(&self.content, LayoutContent::Text { .. })
    }

    pub fn is_bullet(&self) -> bool {
        matches!(&self.content, LayoutContent::Bullet { .. })
    }

    pub fn is_last_in_line(&self) -> bool {
        self.last_in_line
    }

    pub fn start(&self) -> usize {
        match &self.content {
            LayoutContent::Text { start, .. } => *start,
            LayoutContent::Bullet { position, .. } => *position,
            LayoutContent::Drawing { position, .. } => *position,
        }
    }

    pub fn end(&self) -> usize {
        match &self.content {
            LayoutContent::Text { end, .. } => *end,
            LayoutContent::Bullet { position, .. } => *position,
            LayoutContent::Drawing { position, .. } => *position,
        }
    }

    pub fn text_range(&self) -> Range<usize> {
        self.start()..self.end()
    }

    pub fn text_width(&self) -> Twips {
        match &self.content {
            LayoutContent::Text { char_end_pos, .. } => {
                char_end_pos.last().copied().unwrap_or_default()
            }
            _ => Twips::ZERO,
        }
    }

    fn apply_device_origin_residual(&mut self, residual: f64) -> f64 {
        let LayoutContent::Text {
            char_end_pos,
            device_end_positions: Some(stage_end_positions),
            device_origin_residual,
            params,
            ..
        } = &mut self.content
        else {
            return 0.0;
        };

        *device_origin_residual = residual;
        let scale = params.device_font_scale;
        let twips_per_pixel = f64::from(Twips::TWIPS_PER_PIXEL);
        for (local_end, stage_end) in char_end_pos.iter_mut().zip(stage_end_positions.iter()) {
            *local_end =
                Twips::new(((residual + stage_end) / scale * twips_per_pixel).round() as i32);
        }

        let stage_width = stage_end_positions.last().copied().unwrap_or_default();
        let local_width = char_end_pos.last().copied().unwrap_or_default();
        residual + stage_width - local_width.to_pixels() * scale
    }

    fn device_char_x_bounds(&self, position: usize) -> Option<(f64, f64)> {
        let relative_position = position.checked_sub(self.start())?;
        let LayoutContent::Text {
            device_end_positions: Some(end_positions),
            device_origin_residual,
            params,
            ..
        } = &self.content
        else {
            return None;
        };

        let origin = self.bounds().origin().x().to_pixels() * params.device_font_scale
            + device_origin_residual;
        let start = if relative_position == 0 {
            0.0
        } else {
            *end_positions.get(relative_position - 1)?
        };
        Some((
            origin + start,
            origin + end_positions.get(relative_position)?,
        ))
    }

    /// Return x-axis char bounds of the given char relative to the whole layout.
    pub fn char_x_bounds(&self, position: usize) -> Option<(Twips, Twips)> {
        let relative_position = position.checked_sub(self.start())?;

        let LayoutContent::Text { char_end_pos, .. } = &self.content else {
            return None;
        };

        let origin_x = self.bounds().origin().x();

        Some(if relative_position == 0 {
            (origin_x, origin_x + *char_end_pos.get(0)?)
        } else {
            (
                origin_x + *char_end_pos.get(relative_position - 1)?,
                origin_x + *char_end_pos.get(relative_position)?,
            )
        })
    }
}

pub struct LayoutMetrics {
    pub ascent: Twips,
    pub descent: Twips,
    pub leading: Twips,

    pub width: Twips,
    pub height: Twips,

    pub x: Twips,
}

pub struct LayoutBoxIter<'layout, 'gc> {
    lines_iter: Iter<'layout, LayoutLine<'gc>>,
    boxes_iter: Option<Iter<'layout, LayoutBox<'gc>>>,
}

impl<'layout, 'gc> Iterator for LayoutBoxIter<'layout, 'gc> {
    type Item = &'layout LayoutBox<'gc>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(boxes_iter) = self.boxes_iter.as_mut()
                && let Some(next) = boxes_iter.next()
            {
                return Some(next);
            }

            if let Some(next_line) = self.lines_iter.next() {
                self.boxes_iter = Some(next_line.boxes_iter());
            } else {
                self.boxes_iter = None;
                // No more lines
                return None;
            }
        }
    }
}
