use crate::font::glyph::GlyphRef;
use crate::font::{Font, FontMetrics, FontType, Glyph};
use crate::html::TextSpan;
use crate::string::WStr;
use ruffle_render::transform::Transform;
use swf::Twips;

/// Parameters necessary to evaluate a font.
#[derive(Copy, Clone, Debug)]
pub struct EvalParameters {
    /// The height of each glyph, equivalent to a font size.
    pub height: Twips,

    /// Additional letter spacing to be added to or removed from each glyph
    /// after normal or kerned glyph advances are applied.
    pub letter_spacing: Twips,

    /// Stage pixels per local pixel for device-font advances.
    pub device_font_scale: f64,

    /// Whether to allow use of font-provided kerning metrics.
    ///
    /// Fonts can optionally add or remove additional spacing between specific
    /// pairs of letters, separate from the ordinary width between glyphs. This
    /// parameter allows enabling or disabling that feature.
    pub kerning: bool,

    /// The color to render the font with.
    pub color: swf::Color,
}

impl EvalParameters {
    /// Convert the formatting on a text span over to font evaluation
    /// parameters.
    pub fn from_span(span: &TextSpan, device_font_scale: f64) -> Self {
        let color = swf::Color::from_rgb(span.font.color.to_rgb(), 0xFF);
        Self {
            height: Twips::from_pixels(span.font.size),
            letter_spacing: Twips::from_pixels(span.font.letter_spacing),
            device_font_scale,
            kerning: span.font.kerning,
            color,
        }
    }

    /// Get the height that the font would be evaluated at.
    pub fn height(&self) -> Twips {
        self.height
    }
}

pub struct GlyphResolution<'a, 'gc> {
    pub glyph: GlyphRef<'a>,
    pub font: Font<'gc>,
}

impl<'a, 'gc> GlyphResolution<'a, 'gc> {
    pub fn new(glyph: GlyphRef<'a>, font: Font<'gc>) -> Self {
        Self { glyph, font }
    }
}

pub trait FontLike<'gc> {
    /// Resolve a glyph for a char.
    ///
    /// The resolution contains information about the glyph and the font that
    /// provided the glyph.
    fn resolve_glyph(&self, c: char) -> Option<GlyphResolution<'_, 'gc>>;

    /// Returns whether this font contains kerning information.
    fn has_kerning_info(&self) -> bool;

    /// Given a pair of characters, applies the offset that should be applied
    /// to the advance value between these two characters.
    /// Returns 0 twips if no kerning offset exists between these two characters.
    fn get_kerning_offset(&self, left: char, right: char) -> Twips;

    fn metrics(&self) -> FontMetrics;

    fn scale(&self) -> f32;

    fn font_type(&self) -> FontType;

    /// Evaluate this font against a particular string on a glyph-by-glyph
    /// basis.
    ///
    /// This function takes the text string to evaluate against, the base
    /// transform to start from, the height of each glyph, and produces a list
    /// of transforms and glyphs which will be consumed by the `glyph_func`
    /// closure. This corresponds to the series of drawing operations necessary
    /// to render the text on a single horizontal line.
    ///
    /// It's guaranteed that this function will iterate over all characters
    /// from the text, irrespectively of whether they have a glyph or not.
    fn evaluate(
        &self,
        text: &WStr, // TODO: take an `IntoIterator<Item=char>`, to not depend on string representation?
        params: EvalParameters,
        glyph_func: impl FnMut(usize, &Transform, GlyphRef, Twips, Twips),
    ) {
        self.evaluate_with_device_positions(text, params, None, glyph_func);
    }

    /// Optionally retain device glyph endpoints in stage pixels before rounding to local twips.
    fn evaluate_with_device_positions(
        &self,
        text: &WStr,
        params: EvalParameters,
        mut device_end_positions: Option<&mut Vec<f64>>,
        mut glyph_func: impl FnMut(usize, &Transform, GlyphRef, Twips, Twips),
    ) -> f64 {
        let mut transform: Transform = Default::default();
        transform.color_transform.set_mult_color(params.color);

        let baseline = self.metrics().ascent(params.height);

        // TODO [KJ] I'm not sure whether we should iterate over characters here or over code units.
        //   I suspect Flash Player does not support full UTF-16 when displaying and laying out text.
        let mut char_indices = text
            .char_indices()
            .map(|(pos, c)| (pos, c.unwrap_or(char::REPLACEMENT_CHARACTER)))
            .peekable();

        let font_type = self.font_type();
        let kerning_enabled = self.has_kerning_info() && (font_type.is_device() || params.kerning);
        let device_font = font_type == FontType::Device;
        let device_font_scale = params.device_font_scale;
        let twips_per_pixel = f64::from(Twips::TWIPS_PER_PIXEL);
        let device_height = (params.height.to_pixels() * device_font_scale).round_ties_even();
        let device_letter_spacing = if device_font_scale == 1.0 {
            params.letter_spacing.round_to_pixel_ties_even().to_pixels()
        } else {
            let stage_twips = f64::from(params.letter_spacing.get()) * device_font_scale;
            (stage_twips.trunc() / twips_per_pixel).round_ties_even()
        };

        let mut x = Twips::ZERO;
        let mut device_x = 0.0;
        while let Some((pos, c)) = char_indices.next() {
            if let Some(resolution) = self.resolve_glyph(c) {
                let glyph = resolution.glyph;
                let font_scale = resolution.font.scale();
                let scale = params.height.get() as f32 / font_scale;
                let mut advance = glyph.advance();
                if kerning_enabled {
                    let next_char = char_indices.peek().map(|(_, ch)| *ch);
                    let kerning = next_char
                        .map(|ch| self.get_kerning_offset(c, ch))
                        .unwrap_or_default();
                    advance += kerning;
                }
                let twips_advance = if device_font {
                    let unspaced_advance = if device_font_scale == 1.0
                        && params.height == params.height.trunc_to_pixel()
                    {
                        round_to_pixel(Twips::new((advance.get() as f32 * scale) as i32))
                            .to_pixels()
                    } else {
                        let stage_advance =
                            f64::from(advance.get()) * device_height / f64::from(font_scale);
                        ((stage_advance * twips_per_pixel).trunc() / twips_per_pixel).round()
                    };
                    let spaced_advance = unspaced_advance + device_letter_spacing;
                    device_x += if spaced_advance > 0.0 {
                        spaced_advance
                    } else {
                        unspaced_advance
                    };

                    // Convert the cumulative position, so twip rounding in local
                    // coordinates does not accumulate once per glyph.
                    let next_x =
                        Twips::new((device_x / device_font_scale * twips_per_pixel).round() as i32);
                    next_x - x
                } else {
                    Twips::new((advance.get() as f32 * scale) as i32) + params.letter_spacing
                };

                transform.matrix.a = scale;
                transform.matrix.d = scale;
                transform.matrix.ty = if glyph.rendered_at_baseline() {
                    baseline
                } else {
                    Twips::ZERO
                };

                glyph_func(pos, &transform, glyph, twips_advance, x);

                // Step horizontally.
                transform.matrix.tx += twips_advance;
                x += twips_advance;
            } else {
                // No glyph, zero advance.  This makes it possible to use this method for purposes
                // other than rendering the font, e.g. measurement, iterating over characters.
                glyph_func(pos, &transform, Glyph::empty(c).as_ref(), Twips::ZERO, x);
            }
            if let Some(positions) = device_end_positions.as_mut() {
                positions.push(device_x);
            }
        }
        device_x
    }

    /// Measure a particular string's width.
    fn measure(&self, text: &WStr, params: EvalParameters) -> Twips {
        let mut width = Twips::ZERO;

        self.evaluate(text, params, |_pos, _transform, _glyph, advance, x| {
            width = width.max(x + advance);
        });

        width
    }
}

fn round_to_pixel(t: Twips) -> Twips {
    Twips::from_pixels(t.to_pixels().round())
}
