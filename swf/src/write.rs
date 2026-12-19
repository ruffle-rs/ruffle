use crate::{
    error::{Error, Result},
    string::SwfStr,
    tag_code::TagCode,
    types::*,
};
use bitter::{BigEndianWriter, BitWriter as TBitWriter};
use std::cmp::max;
use std::io::{self, Write};

/// Writes an SWF file to an output stream.
/// # Example
/// ```
/// use swf::*;
///
/// let header = Header {
///     compression: Compression::Zlib,
///     version: 6,
///     stage_size: Rectangle {
///         x_min: Twips::ZERO,
///         x_max: Twips::from_pixels(400.0),
///         y_min: Twips::ZERO,
///         y_max: Twips::from_pixels(400.0),
///     },
///     frame_rate: Fixed8::from_f32(60.0),
///     num_frames: 1,
/// };
/// let tags = [
///     Tag::SetBackgroundColor(Color { r: 255, g: 0, b: 0, a: 255 }),
///     Tag::ShowFrame,
/// ];
/// let output = Vec::new();
/// swf::write_swf(&header, &tags, output).unwrap();
/// ```
pub fn write_swf<W: Write>(header: &Header, tags: &[Tag<'_>], output: W) -> Result<()> {
    // Write SWF body.
    let mut swf_body = Vec::new();
    {
        let mut writer = Writer::new(&mut swf_body, header.version);
        // Write main timeline tag list.
        writer.write_tag_list(tags)?;
    }
    write_swf_raw_tags(header, &swf_body, output)
}

/// Writes a single tag, including its header, to an output stream.
///
/// Unlike [`write_swf`], no implicit `End` tag is appended.
pub fn write_tag<W: Write>(tag: &Tag<'_>, swf_version: u8, output: W) -> Result<()> {
    Writer::new(output, swf_version).write_tag(tag)
}

/// Writes a SWF to the output stream, where the tag list has already been serialized to bytes.
/// This still appends other header information such as stage size.
pub fn write_swf_raw_tags<W: Write>(header: &Header, tags: &[u8], mut output: W) -> Result<()> {
    output.write_all(match header.compression {
        Compression::None => b"FWS",
        Compression::Zlib => b"CWS",
        Compression::Lzma => b"ZWS",
    })?;
    output.write_all(&[header.version])?;

    // Write SWF body.
    let mut swf_body = Vec::new();
    {
        let mut writer = Writer::new(&mut swf_body, header.version);

        writer.write_rectangle(&header.stage_size)?;
        writer.write_fixed8(header.frame_rate)?;
        writer.write_u16(header.num_frames)?;
    }
    swf_body.extend_from_slice(tags);

    // Write SWF header.
    // Uncompressed SWF length.
    let swf_len = swf_body.len() as u32 + 8;
    output.write_all(&u32::to_le_bytes(swf_len))?;

    // Compress SWF body.
    match header.compression {
        Compression::None => output.write_all(&swf_body)?,

        Compression::Zlib => write_zlib_swf(&mut output, &swf_body)?,

        Compression::Lzma => {
            write_lzma_swf(&mut output, &swf_body)?;
            // 5 bytes of garbage data?
            //output.write_all(&[0xFF, 0xB5, 0xE6, 0xF8, 0xCB])?;
        }
    }

    Ok(())
}

#[cfg(feature = "flate2")]
fn write_zlib_swf<W: Write>(mut output: W, swf_body: &[u8]) -> Result<()> {
    use flate2::Compression;
    use flate2::write::ZlibEncoder;
    let mut encoder = ZlibEncoder::new(&mut output, Compression::best());
    encoder.write_all(swf_body)?;
    encoder.finish()?;
    Ok(())
}

#[cfg(not(feature = "flate2"))]
fn write_zlib_swf<W: Write>(_output: W, _swf_body: &[u8]) -> Result<()> {
    Err(Error::unsupported(
        "Support for Zlib compressed SWFs is not enabled.",
    ))
}

#[cfg(feature = "lzma")]
fn write_lzma_swf<W: Write>(mut output: W, mut swf_body: &[u8]) -> Result<()> {
    // Compress data using LZMA.
    let mut data = vec![];
    lzma_rs::lzma_compress(&mut swf_body, &mut data)?;

    // Flash uses a mangled LZMA header, so we have to massage it into the SWF format.
    // https://helpx.adobe.com/flash-player/kb/exception-thrown-you-decompress-lzma-compressed.html
    let adjusted_len = data.len() as u32 - 13; // Compressed length (- 13 to not include lzma header)
    output.write_all(&u32::to_le_bytes(adjusted_len))?;
    output.write_all(&data[0..5])?; // LZMA properties
    output.write_all(&data[13..])?; // Data
    Ok(())
}

#[cfg(not(feature = "lzma"))]
fn write_lzma_swf<W: Write>(_output: W, _swf_body: &[u8]) -> Result<()> {
    Err(Error::unsupported(
        "Support for LZMA compressed SWFs is not enabled.",
    ))
}

macro_rules! impl_write_little_endian {
    ( $($name:ident for $ty:ty;)* ) => {$(
        #[inline]
        fn $name(&mut self, n: $ty) -> io::Result<()> {
            self.as_writer().write_all(&n.to_le_bytes())
        }
    )*}
}

pub trait SwfWriteExt {
    fn as_writer(&mut self) -> &mut impl Write;

    impl_write_little_endian! {
        write_u8 for u8;
        write_u16 for u16;
        write_u32 for u32;
        write_u64 for u64;
        write_i8 for i8;
        write_i16 for i16;
        write_i32 for i32;
        write_i64 for i64;
        write_f32 for f32;
        write_f64 for f64;
    }

    #[inline]
    fn write_string(&mut self, s: &'_ SwfStr) -> io::Result<()> {
        self.as_writer().write_all(s.as_bytes())?;
        self.write_u8(0)
    }
}

pub(crate) struct BitWriter<W: Write> {
    bits: BigEndianWriter<W>,
}

impl<W: Write> BitWriter<W> {
    #[inline]
    pub(crate) fn write_bit(&mut self, bit: bool) -> io::Result<()> {
        self.bits.write_bit(bit)
    }

    /// A variant of `write_ubits` for when the number of bits to write is
    /// a *c*ompile-*t*ime constant. This should be more efficient.
    #[inline]
    pub(crate) fn write_ubits_ct<const NUM_BITS: u32>(&mut self, n: u32) -> io::Result<()> {
        const { assert!(NUM_BITS <= u32::BITS) };
        self.bits.write_bits(NUM_BITS, n.into())
    }

    /// If `num_bits` is a compile-time constant, consider `write_ubits_ct` instead.
    #[inline]
    pub(crate) fn write_ubits(&mut self, num_bits: u32, n: u32) -> io::Result<()> {
        debug_assert!(num_bits <= u32::BITS);
        self.bits.write_bits(num_bits, n.into())
    }

    #[inline]
    pub(crate) fn write_sbits(&mut self, num_bits: u32, n: i32) -> io::Result<()> {
        debug_assert!(num_bits <= i32::BITS);
        self.bits.write_signed_bits(num_bits, n.into())
    }

    #[inline]
    pub(crate) fn write_sbits_fixed8(&mut self, num_bits: u32, n: Fixed8) -> io::Result<()> {
        debug_assert!(num_bits <= u16::BITS);
        self.bits.write_signed_bits(num_bits, n.get().into())
    }

    #[inline]
    pub(crate) fn write_sbits_twips(&mut self, num_bits: u32, twips: Twips) -> io::Result<()> {
        debug_assert!(num_bits <= i32::BITS);
        self.bits.write_signed_bits(num_bits, twips.get().into())
    }

    #[inline]
    pub(crate) fn write_fbits(&mut self, num_bits: u32, n: Fixed16) -> io::Result<()> {
        debug_assert!(num_bits <= i32::BITS);
        self.bits.write_signed_bits(num_bits, n.get().into())
    }

    #[inline]
    pub(crate) fn writer(&mut self) -> io::Result<&mut W> {
        // This aligns the writer to a byte boundary.
        TBitWriter::flush(&mut self.bits)?;
        Ok(self.bits.get_mut())
    }
}

impl<W: Write> Drop for BitWriter<W> {
    #[inline]
    fn drop(&mut self) {
        let _ = TBitWriter::flush(&mut self.bits);
    }
}

pub(crate) struct Writer<W: Write> {
    pub(crate) output: W,
    pub(crate) version: u8,
}

impl<W: Write> SwfWriteExt for Writer<W> {
    #[inline]
    fn as_writer(&mut self) -> &mut impl Write {
        &mut self.output
    }
}

impl<W: Write> Writer<W> {
    pub(crate) fn new(output: W, version: u8) -> Self {
        Self { output, version }
    }

    #[inline]
    pub(crate) fn bits(&mut self) -> BitWriter<&mut W> {
        BitWriter {
            bits: BigEndianWriter::new(&mut self.output),
        }
    }

    #[inline]
    pub(crate) fn write_fixed8(&mut self, n: Fixed8) -> io::Result<()> {
        self.write_i16(n.get())
    }

    #[inline]
    fn write_fixed16(&mut self, n: Fixed16) -> io::Result<()> {
        self.write_i32(n.get())
    }

    fn write_encoded_u32(&mut self, mut n: u32) -> Result<()> {
        loop {
            let mut byte = (n & 0b01111111) as u8;
            n >>= 7;
            if n != 0 {
                byte |= 0b10000000;
            }
            self.write_u8(byte)?;
            if n == 0 {
                break;
            }
        }
        Ok(())
    }

    pub(crate) fn write_rectangle(&mut self, rectangle: &Rectangle<Twips>) -> Result<()> {
        let num_bits = [
            rectangle.x_min,
            rectangle.x_max,
            rectangle.y_min,
            rectangle.y_max,
        ]
        .iter()
        .map(|x| count_sbits_twips(*x))
        .max()
        .unwrap();
        let mut bits = self.bits();
        bits.write_ubits_ct::<5>(num_bits)?;
        bits.write_sbits_twips(num_bits, rectangle.x_min)?;
        bits.write_sbits_twips(num_bits, rectangle.x_max)?;
        bits.write_sbits_twips(num_bits, rectangle.y_min)?;
        bits.write_sbits_twips(num_bits, rectangle.y_max)?;
        Ok(())
    }

    pub(crate) fn write_character_id(&mut self, id: CharacterId) -> Result<()> {
        self.write_u16(id)?;
        Ok(())
    }

    pub(crate) fn write_rgb(&mut self, color: Color) -> Result<()> {
        self.write_u8(color.r)?;
        self.write_u8(color.g)?;
        self.write_u8(color.b)?;
        Ok(())
    }

    pub(crate) fn write_rgba(&mut self, color: Color) -> Result<()> {
        self.write_u8(color.r)?;
        self.write_u8(color.g)?;
        self.write_u8(color.b)?;
        self.write_u8(color.a)?;
        Ok(())
    }

    fn write_color_transform(
        &mut self,
        color_transform: &ColorTransform,
        has_alpha: bool,
    ) -> Result<()> {
        // TODO: Assert that alpha is 1.0 when `has_alpha` is false?
        let num_channels = if has_alpha { 4 } else { 3 };
        let multiply = &[
            color_transform.r_multiply,
            color_transform.g_multiply,
            color_transform.b_multiply,
            color_transform.a_multiply,
        ][..num_channels];
        let add = &[
            color_transform.r_add,
            color_transform.g_add,
            color_transform.b_add,
            color_transform.a_add,
        ][..num_channels];
        let has_mult = multiply.iter().any(|n| !n.is_one());
        let has_add = add.iter().any(|&n| n != 0);
        let mut bits = self.bits();
        bits.write_bit(has_add)?;
        bits.write_bit(has_mult)?;
        let mut num_bits = if has_mult {
            multiply
                .iter()
                .map(|n| count_sbits(n.get().into()))
                .max()
                .unwrap()
        } else {
            0
        };
        if has_add {
            num_bits = max(
                num_bits,
                add.iter().map(|n| count_sbits((*n).into())).max().unwrap(),
            );
        }
        bits.write_ubits_ct::<4>(num_bits)?;
        if has_mult {
            for &n in multiply {
                bits.write_sbits_fixed8(num_bits, n)?;
            }
        }
        if has_add {
            for &n in add {
                bits.write_sbits(num_bits, n.into())?;
            }
        }
        Ok(())
    }

    pub(crate) fn write_matrix(&mut self, m: &Matrix) -> Result<()> {
        let mut bits = self.bits();
        // Scale
        let has_scale = m.a != Fixed16::ONE || m.d != Fixed16::ONE;
        bits.write_bit(has_scale)?;
        if has_scale {
            let num_bits = max(count_fbits(m.a), count_fbits(m.d));
            bits.write_ubits_ct::<5>(num_bits)?;
            bits.write_fbits(num_bits, m.a)?;
            bits.write_fbits(num_bits, m.d)?;
        }
        // Rotate/Skew
        let has_rotate_skew = m.b != Fixed16::ZERO || m.c != Fixed16::ZERO;
        bits.write_bit(has_rotate_skew)?;
        if has_rotate_skew {
            let num_bits = max(count_fbits(m.b), count_fbits(m.c));
            bits.write_ubits_ct::<5>(num_bits)?;
            bits.write_fbits(num_bits, m.b)?;
            bits.write_fbits(num_bits, m.c)?;
        }
        // Translate (always written)
        let num_bits = max(count_sbits_twips(m.tx), count_sbits_twips(m.ty));
        bits.write_ubits_ct::<5>(num_bits)?;
        bits.write_sbits_twips(num_bits, m.tx)?;
        bits.write_sbits_twips(num_bits, m.ty)?;
        Ok(())
    }

    pub(crate) fn write_language(&mut self, language: Language) -> Result<()> {
        self.write_u8(language as u8)?;
        Ok(())
    }

    fn write_tag(&mut self, tag: &Tag) -> Result<()> {
        match *tag {
            Tag::ShowFrame => self.write_tag_header(TagCode::ShowFrame, 0)?,

            Tag::ExportAssets(ref exports) => self.write_export_assets(&exports[..])?,

            Tag::Protect(password) => {
                if let Some(password_md5) = password {
                    self.write_tag_header(TagCode::Protect, password_md5.len() + 3)?;
                    self.write_u16(0)?; // Two null bytes? Not specified in SWF19.
                    self.write_string(password_md5)?;
                } else {
                    self.write_tag_header(TagCode::Protect, 0)?;
                }
            }

            Tag::CsmTextSettings(ref settings) => {
                self.write_tag_header(TagCode::CsmTextSettings, 12)?;
                self.write_character_id(settings.id)?;
                self.write_u8(
                    if settings.use_advanced_rendering {
                        0b01_000000
                    } else {
                        0
                    } | ((settings.grid_fit as u8) << 3),
                )?;
                self.write_f32(settings.thickness)?;
                self.write_f32(settings.sharpness)?;
                self.write_u8(0)?; // Reserved (0).
            }

            Tag::DefineBinaryData(ref binary_data) => self.write_define_binary_data(binary_data)?,

            Tag::DefineBits { id, jpeg_data } => {
                self.write_tag_header(TagCode::DefineBits, jpeg_data.len() + 2)?;
                self.write_u16(id)?;
                self.output.write_all(jpeg_data)?;
            }

            Tag::DefineBitsJpeg2 { id, jpeg_data } => {
                self.write_tag_header(TagCode::DefineBitsJpeg2, jpeg_data.len() + 2)?;
                self.write_u16(id)?;
                self.output.write_all(jpeg_data)?;
            }

            Tag::DefineBitsJpeg3(ref jpeg) => {
                // DefineBitsJPEG4 is DefineBitsJPEG3 with a deblocking parameter
                // between the offset of the alpha data and the image data.
                let (tag_code, header_len) = if jpeg.version >= 4 {
                    (TagCode::DefineBitsJpeg4, 8)
                } else {
                    (TagCode::DefineBitsJpeg3, 6)
                };
                self.write_tag_header(
                    tag_code,
                    jpeg.data.len() + jpeg.alpha_data.len() + header_len,
                )?;
                self.write_u16(jpeg.id)?;
                self.write_u32(jpeg.data.len() as u32)?;
                if jpeg.version >= 4 {
                    self.write_fixed8(jpeg.deblocking)?;
                }
                // TODO(Herschel): Verify deblocking parameter is zero in version 3.
                self.output.write_all(jpeg.data)?;
                self.output.write_all(jpeg.alpha_data)?;
            }

            Tag::DefineBitsLossless(ref tag) => {
                let mut length = 7 + tag.data.len();
                if let BitmapFormat::ColorMap8 { .. } = tag.format {
                    length += 1;
                }
                // TODO(Herschel): Throw error if RGB15 in tag version 2.
                let tag_code = if tag.version == 1 {
                    TagCode::DefineBitsLossless
                } else {
                    TagCode::DefineBitsLossless2
                };
                self.write_tag_header(tag_code, length)?;
                self.write_character_id(tag.id)?;
                let format_id = match tag.format {
                    BitmapFormat::ColorMap8 { .. } => 3,
                    BitmapFormat::Rgb15 => 4,
                    BitmapFormat::Rgb32 => 5,
                };
                self.write_u8(format_id)?;
                self.write_u16(tag.width)?;
                self.write_u16(tag.height)?;
                if let BitmapFormat::ColorMap8 { num_colors } = tag.format {
                    self.write_u8(num_colors)?;
                }
                self.output.write_all(tag.data)?;
            }

            Tag::DefineButton(ref button) => self.write_define_button(button)?,

            Tag::DefineButton2(ref button) => self.write_define_button_2(button)?,

            Tag::DefineButtonColorTransform(ref button_color) => {
                let mut buf = Vec::new();
                {
                    let mut writer = Writer::new(&mut buf, self.version);
                    writer.write_character_id(button_color.id)?;
                    for color_transform in &button_color.color_transforms {
                        writer.write_color_transform(color_transform, false)?;
                    }
                }
                self.write_tag_header(TagCode::DefineButtonCxform, buf.len())?;
                self.output.write_all(&buf)?;
            }

            Tag::DefineButtonSound(ref button_sounds) => {
                let mut buf = Vec::new();
                {
                    let mut writer = Writer::new(&mut buf, self.version);
                    writer.write_u16(button_sounds.id)?;
                    writer.write_button_sound(button_sounds.over_to_up_sound.as_ref())?;
                    writer.write_button_sound(button_sounds.up_to_over_sound.as_ref())?;
                    writer.write_button_sound(button_sounds.over_to_down_sound.as_ref())?;
                    writer.write_button_sound(button_sounds.down_to_over_sound.as_ref())?;
                }
                self.write_tag_header(TagCode::DefineButtonSound, buf.len())?;
                self.output.write_all(&buf)?;
            }

            Tag::DefineEditText(ref edit_text) => self.write_define_edit_text(edit_text)?,

            Tag::DefineFont(ref font) => self.write_define_font_1(font)?,
            Tag::DefineFont2(ref font) => self.write_define_font_2(font)?,
            Tag::DefineFont4(ref font) => self.write_define_font_4(font)?,

            Tag::DefineFontAlignZones {
                id,
                thickness,
                ref zones,
            } => {
                self.write_tag_header(TagCode::DefineFontAlignZones, 3 + 10 * zones.len())?;
                self.write_character_id(id)?;
                self.write_u8((thickness as u8) << 6)?;
                for zone in zones {
                    self.write_u8(2)?; // Always 2 dimensions.
                    self.write_i16(zone.left)?;
                    self.write_i16(zone.width)?;
                    self.write_i16(zone.bottom)?;
                    self.write_i16(zone.height)?;
                    self.write_u8(((zone.has_y as u8) << 1) | zone.has_x as u8)?;
                }
            }

            Tag::DefineFontInfo(ref font_info) => self.write_define_font_info(font_info)?,

            Tag::DefineFontName {
                id,
                name,
                copyright_info,
            } => {
                let len = name.len() + copyright_info.len() + 4;
                self.write_tag_header(TagCode::DefineFontName, len)?;
                self.write_character_id(id)?;
                self.write_string(name)?;
                self.write_string(copyright_info)?;
            }

            Tag::DefineMorphShape(ref define_morph_shape) => {
                self.write_define_morph_shape(define_morph_shape)?
            }

            Tag::DefineScalingGrid {
                id,
                ref splitter_rect,
            } => {
                let mut buf = Vec::new();
                {
                    let mut writer = Writer::new(&mut buf, self.version);
                    writer.write_u16(id)?;
                    writer.write_rectangle(splitter_rect)?;
                }
                self.write_tag_header(TagCode::DefineScalingGrid, buf.len())?;
                self.output.write_all(&buf)?;
            }

            Tag::DefineShape(ref shape) => self.write_define_shape(shape)?,
            Tag::DefineSound(ref sound) => self.write_define_sound(sound)?,
            Tag::DefineSprite(ref sprite) => self.write_define_sprite(sprite)?,
            Tag::DefineText(ref text) => self.write_define_text(text, 1)?,
            Tag::DefineText2(ref text) => self.write_define_text(text, 2)?,
            Tag::DefineVideoStream(ref video) => self.write_define_video_stream(video)?,
            Tag::DoAbc(data) => {
                self.write_tag_header(TagCode::DoAbc, data.len())?;
                self.output.write_all(data)?;
            }
            Tag::DoAbc2(ref do_abc) => {
                let len = do_abc.data.len() + do_abc.name.len() + 5;
                self.write_tag_header(TagCode::DoAbc2, len)?;
                self.write_u32(do_abc.flags.bits())?;
                self.write_string(do_abc.name)?;
                self.output.write_all(do_abc.data)?;
            }
            Tag::DoAction(action_data) => {
                self.write_tag_header(TagCode::DoAction, action_data.len())?;
                self.output.write_all(action_data)?;
            }
            Tag::DoInitAction { id, action_data } => {
                self.write_tag_header(TagCode::DoInitAction, action_data.len() + 2)?;
                self.write_u16(id)?;
                self.output.write_all(action_data)?;
            }

            Tag::EnableDebugger(password_md5) => {
                let len = password_md5.len() + 1;
                self.write_tag_header(TagCode::EnableDebugger, len)?;
                self.write_string(password_md5)?;
            }
            Tag::EnableDebugger2(password_md5) => {
                let len = password_md5.len() + 1;
                self.write_tag_header(TagCode::EnableDebugger2, len + 2)?;
                self.write_u16(0)?; // Reserved
                self.write_string(password_md5)?;
            }

            Tag::EnableTelemetry { password_hash } => {
                self.write_tag_header(TagCode::EnableTelemetry, password_hash.len() + 2)?;
                self.write_u16(0)?;
                self.output.write_all(password_hash)?;
            }

            Tag::End => self.write_tag_header(TagCode::End, 0)?,

            Tag::ImportAssets { url, ref imports } | Tag::ImportAssets2 { url, ref imports } => {
                let num_imports = u16::try_from(imports.len())
                    .map_err(|_| Error::invalid_data("More than 65535 imported assets"))?;
                let len =
                    imports.iter().map(|e| e.name.len() + 3).sum::<usize>() + url.len() + 1 + 2;
                if matches!(tag, Tag::ImportAssets2 { .. }) {
                    self.write_tag_header(TagCode::ImportAssets2, len + 2)?;
                    self.write_string(url)?;
                    self.write_u8(1)?;
                    self.write_u8(0)?;
                } else {
                    self.write_tag_header(TagCode::ImportAssets, len)?;
                    self.write_string(url)?;
                }
                self.write_u16(num_imports)?;
                for &ExportedAsset { id, name } in imports {
                    self.write_u16(id)?;
                    self.write_string(name)?;
                }
            }

            Tag::JpegTables(data) => {
                self.write_tag_header(TagCode::JpegTables, data.len())?;
                self.output.write_all(data)?;
            }

            Tag::Metadata(metadata) => {
                self.write_tag_header(TagCode::Metadata, metadata.len() + 1)?;
                self.write_string(metadata)?;
            }

            // TODO: Allow clone of color.
            Tag::SetBackgroundColor(color) => {
                self.write_tag_header(TagCode::SetBackgroundColor, 3)?;
                self.write_rgb(color)?;
            }

            Tag::ScriptLimits {
                max_recursion_depth,
                timeout_in_seconds,
            } => {
                self.write_tag_header(TagCode::ScriptLimits, 4)?;
                self.write_u16(max_recursion_depth)?;
                self.write_u16(timeout_in_seconds)?;
            }

            Tag::SetTabIndex { depth, tab_index } => {
                self.write_tag_header(TagCode::SetTabIndex, 4)?;
                self.write_u16(depth)?;
                self.write_u16(tab_index)?;
            }

            Tag::PlaceObject(ref place_object) => match place_object.version {
                1 => self.write_place_object(place_object)?,
                2 => self.write_place_object_2_or_3(place_object, 2)?,
                3 => self.write_place_object_2_or_3(place_object, 3)?,
                4 => self.write_place_object_2_or_3(place_object, 4)?,
                _ => return Err(Error::invalid_data("Invalid PlaceObject version.")),
            },

            Tag::RemoveObject(ref remove_object) => {
                if let Some(id) = remove_object.character_id {
                    self.write_tag_header(TagCode::RemoveObject, 4)?;
                    self.write_u16(id)?;
                } else {
                    self.write_tag_header(TagCode::RemoveObject2, 2)?;
                }
                self.write_u16(remove_object.depth)?;
            }

            Tag::SoundStreamBlock(data) => {
                self.write_tag_header(TagCode::SoundStreamBlock, data.len())?;
                self.output.write_all(data)?;
            }

            Tag::SoundStreamHead(ref sound_stream_head) => {
                self.write_sound_stream_head(sound_stream_head, 1)?;
            }

            Tag::SoundStreamHead2(ref sound_stream_head) => {
                self.write_sound_stream_head(sound_stream_head, 2)?;
            }

            Tag::StartSound(ref start_sound) => {
                let sound_info = &start_sound.sound_info;
                let length = 3
                    + if sound_info.in_sample.is_some() { 4 } else { 0 }
                    + if sound_info.out_sample.is_some() {
                        4
                    } else {
                        0
                    }
                    + if sound_info.num_loops > 1 { 2 } else { 0 }
                    + if let Some(ref e) = sound_info.envelope {
                        e.len() * 8 + 1
                    } else {
                        0
                    };
                self.write_tag_header(TagCode::StartSound, length)?;
                self.write_u16(start_sound.id)?;
                self.write_sound_info(sound_info)?;
            }

            Tag::StartSound2 {
                class_name,
                ref sound_info,
            } => {
                let length = class_name.len()
                    + 2
                    + if sound_info.in_sample.is_some() { 4 } else { 0 }
                    + if sound_info.out_sample.is_some() {
                        4
                    } else {
                        0
                    }
                    + if sound_info.num_loops > 1 { 2 } else { 0 }
                    + if let Some(ref e) = sound_info.envelope {
                        e.len() * 8 + 1
                    } else {
                        0
                    };
                self.write_tag_header(TagCode::StartSound2, length)?;
                self.write_string(class_name)?;
                self.write_sound_info(sound_info)?;
            }

            Tag::SymbolClass(ref symbols) => {
                let num_symbols = u16::try_from(symbols.len())
                    .map_err(|_| Error::invalid_data("More than 65535 symbol classes"))?;
                let len = symbols
                    .iter()
                    .map(|e| e.class_name.len() + 3)
                    .sum::<usize>()
                    + 2;
                self.write_tag_header(TagCode::SymbolClass, len)?;
                self.write_u16(num_symbols)?;
                for &SymbolClassLink { id, class_name } in symbols {
                    self.write_u16(id)?;
                    self.write_string(class_name)?;
                }
            }

            Tag::VideoFrame(ref frame) => {
                self.write_tag_header(TagCode::VideoFrame, 4 + frame.data.len())?;
                self.write_character_id(frame.stream_id)?;
                self.write_u16(frame.frame_num)?;
                self.output.write_all(frame.data)?;
            }

            Tag::FileAttributes(attributes) => {
                self.write_tag_header(TagCode::FileAttributes, 4)?;
                self.write_u32(attributes.bits() as u32)?;
            }

            Tag::FrameLabel(FrameLabel { label, is_anchor }) => {
                let length = label.len() + if is_anchor { 2 } else { 1 };
                self.write_tag_header(TagCode::FrameLabel, length)?;
                self.write_string(label)?;
                if is_anchor {
                    self.write_u8(1)?;
                }
            }

            Tag::DefineSceneAndFrameLabelData(ref data) => {
                self.write_define_scene_and_frame_label_data(data)?
            }
            Tag::ProductInfo(ref product_info) => self.write_product_info(product_info)?,
            Tag::DebugId(ref debug_id) => self.write_debug_id(debug_id)?,
            Tag::NameCharacter(ref name_character) => self.write_name_character(name_character)?,
            Tag::Unknown { tag_code, data } => {
                self.write_tag_code_and_length(tag_code, data.len())?;
                self.output.write_all(data)?;
            }
        }
        Ok(())
    }

    fn write_define_button(&mut self, button: &Button) -> Result<()> {
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, self.version);
            writer.write_u16(button.id)?;
            for record in &button.records {
                writer.write_button_record(record, 1)?;
            }
            writer.write_u8(0)?; // End button records
            // TODO: Assert we have some action.
            writer.output.write_all(button.actions[0].action_data)?;
        }
        self.write_tag_header(TagCode::DefineButton, buf.len())?;
        self.output.write_all(&buf)?;
        Ok(())
    }

    fn write_define_button_2(&mut self, button: &Button) -> Result<()> {
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, self.version);
            writer.write_u16(button.id)?;
            let flags = if button.is_track_as_menu { 1 } else { 0 };
            writer.write_u8(flags)?;

            let mut record_data = Vec::new();
            {
                let mut writer_2 = Writer::new(&mut record_data, self.version);
                for record in &button.records {
                    writer_2.write_button_record(record, 2)?;
                }
                writer_2.write_u8(0)?; // End button records
            }

            // Write action offset, this is explicitly 0 when there are no actions.
            if button.actions.is_empty() {
                writer.write_u16(0)?;
            } else {
                let action_offset = u16::try_from(record_data.len() + 2)
                    .map_err(|_| Error::invalid_data("Button records are too long"))?;
                writer.write_u16(action_offset)?;
            }

            writer.output.write_all(&record_data)?;

            let mut iter = button.actions.iter().peekable();
            while let Some(action) = iter.next() {
                if iter.peek().is_some() {
                    let length = u16::try_from(action.action_data.len() + 4)
                        .map_err(|_| Error::invalid_data("Button action is too long"))?;
                    writer.write_u16(length)?;
                } else {
                    writer.write_u16(0)?;
                }
                let flags = action.conditions.bits();
                writer.write_u16(flags)?;
                writer.output.write_all(action.action_data)?;
            }
        }
        self.write_tag_header(TagCode::DefineButton2, buf.len())?;
        self.output.write_all(&buf)?;
        Ok(())
    }

    fn write_define_scene_and_frame_label_data(
        &mut self,
        data: &DefineSceneAndFrameLabelData,
    ) -> Result<()> {
        let mut buf = Vec::with_capacity((data.scenes.len() + data.frame_labels.len()) * 4);
        {
            let mut writer = Writer::new(&mut buf, self.version);
            writer.write_encoded_u32(data.scenes.len() as u32)?;
            for scene in &data.scenes {
                writer.write_encoded_u32(scene.frame_num)?;
                writer.write_string(scene.label)?;
            }
            writer.write_encoded_u32(data.frame_labels.len() as u32)?;
            for frame_label in &data.frame_labels {
                writer.write_encoded_u32(frame_label.frame_num)?;
                writer.write_string(frame_label.label)?;
            }
        }
        self.write_tag_header(TagCode::DefineSceneAndFrameLabelData, buf.len())?;
        self.output.write_all(&buf)?;
        Ok(())
    }

    fn write_define_sound(&mut self, sound: &Sound) -> Result<()> {
        self.write_tag_header(TagCode::DefineSound, 7 + sound.data.len())?;
        self.write_u16(sound.id)?;
        self.write_sound_format(&sound.format)?;
        self.write_u32(sound.num_samples)?;
        self.output.write_all(sound.data)?;
        Ok(())
    }

    fn write_define_sprite(&mut self, sprite: &Sprite) -> Result<()> {
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, self.version);
            writer.write_u16(sprite.id)?;
            writer.write_u16(sprite.num_frames)?;
            writer.write_tag_list(&sprite.tags)?;
        };
        self.write_tag_header(TagCode::DefineSprite, buf.len())?;
        self.output.write_all(&buf)?;
        Ok(())
    }

    fn write_export_assets(&mut self, exports: &[ExportedAsset]) -> Result<()> {
        let num_exports = u16::try_from(exports.len())
            .map_err(|_| Error::invalid_data("More than 65535 exported assets"))?;
        let len = exports.iter().map(|e| e.name.len() + 1).sum::<usize>() + exports.len() * 2 + 2;
        self.write_tag_header(TagCode::ExportAssets, len)?;
        self.write_u16(num_exports)?;
        for &ExportedAsset { id, name } in exports {
            self.write_u16(id)?;
            self.write_string(name)?;
        }
        Ok(())
    }

    fn write_button_record(&mut self, record: &ButtonRecord, tag_version: u8) -> Result<()> {
        // TODO: Validate version
        let flags = if record.blend_mode != BlendMode::Normal {
            0b10_0000
        } else {
            0
        } | if !record.filters.is_empty() {
            0b1_0000
        } else {
            0
        } | record.states.bits();
        self.write_u8(flags)?;
        self.write_u16(record.id)?;
        self.write_u16(record.depth)?;
        self.write_matrix(&record.matrix)?;
        if tag_version >= 2 {
            self.write_color_transform(&record.color_transform, true)?;
            if !record.filters.is_empty() {
                self.write_filters(&record.filters)?;
            }
            if record.blend_mode != BlendMode::Normal {
                self.write_blend_mode(record.blend_mode)?;
            }
        }
        Ok(())
    }

    fn write_blend_mode(&mut self, blend_mode: BlendMode) -> Result<()> {
        self.write_u8(blend_mode as u8)?;
        Ok(())
    }

    fn write_place_object(&mut self, place_object: &PlaceObject) -> Result<()> {
        // TODO: Assert that the extraneous fields are the defaults.
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, self.version);
            if let PlaceObjectAction::Place(character_id) = place_object.action {
                writer.write_u16(character_id)?;
            } else {
                return Err(Error::invalid_data(
                    "PlaceObject version 1 can only use a Place action.",
                ));
            }
            writer.write_u16(place_object.depth)?;
            if let Some(ref matrix) = place_object.matrix {
                writer.write_matrix(matrix)?;
            } else {
                writer.write_matrix(&Matrix::IDENTITY)?;
            }
            if let Some(ref color_transform) = place_object.color_transform {
                writer.write_color_transform(color_transform, false)?;
            }
        }
        self.write_tag_header(TagCode::PlaceObject, buf.len())?;
        self.output.write_all(&buf)?;
        Ok(())
    }

    fn write_place_object_2_or_3(
        &mut self,
        place_object: &PlaceObject,
        place_object_version: u8,
    ) -> Result<()> {
        let mut buf = Vec::new();
        {
            // TODO: Assert version.
            let mut writer = Writer::new(&mut buf, self.version);

            let mut flags = PlaceFlag::empty();
            flags.set(
                PlaceFlag::MOVE,
                matches!(
                    place_object.action,
                    PlaceObjectAction::Modify | PlaceObjectAction::Replace(_)
                ),
            );
            flags.set(
                PlaceFlag::HAS_CHARACTER,
                matches!(
                    place_object.action,
                    PlaceObjectAction::Place(_) | PlaceObjectAction::Replace(_)
                ),
            );
            flags.set(PlaceFlag::HAS_MATRIX, place_object.matrix.is_some());
            flags.set(
                PlaceFlag::HAS_COLOR_TRANSFORM,
                place_object.color_transform.is_some(),
            );
            flags.set(PlaceFlag::HAS_RATIO, place_object.ratio.is_some());
            flags.set(PlaceFlag::HAS_NAME, place_object.name.is_some());
            flags.set(PlaceFlag::HAS_CLIP_DEPTH, place_object.clip_depth.is_some());
            flags.set(
                PlaceFlag::HAS_CLIP_ACTIONS,
                place_object.clip_actions.is_some(),
            );

            if place_object_version >= 3 {
                flags.set(PlaceFlag::HAS_FILTER_LIST, place_object.filters.is_some());
                flags.set(PlaceFlag::HAS_BLEND_MODE, place_object.blend_mode.is_some());
                flags.set(
                    PlaceFlag::HAS_CACHE_AS_BITMAP,
                    place_object.is_bitmap_cached.is_some(),
                );
                flags.set(PlaceFlag::HAS_CLASS_NAME, place_object.class_name.is_some());
                flags.set(PlaceFlag::HAS_IMAGE, place_object.has_image);
                flags.set(PlaceFlag::HAS_VISIBLE, place_object.is_visible.is_some());
                flags.set(
                    PlaceFlag::OPAQUE_BACKGROUND,
                    place_object.background_color.is_some(),
                );
                writer.write_u16(flags.bits())?;
            } else {
                writer.write_u8(flags.bits() as u8)?;
            }

            writer.write_u16(place_object.depth)?;

            if place_object_version >= 3
                && let Some(class_name) = place_object.class_name
            {
                writer.write_string(class_name)?;
            }

            match place_object.action {
                PlaceObjectAction::Place(character_id)
                | PlaceObjectAction::Replace(character_id) => writer.write_u16(character_id)?,
                PlaceObjectAction::Modify | PlaceObjectAction::None => (),
            }
            if let Some(ref matrix) = place_object.matrix {
                writer.write_matrix(matrix)?;
            };
            if let Some(ref color_transform) = place_object.color_transform {
                writer.write_color_transform(color_transform, true)?;
            };
            if let Some(ratio) = place_object.ratio {
                writer.write_u16(ratio)?;
            }
            if let Some(name) = place_object.name {
                writer.write_string(name)?;
            };
            if let Some(clip_depth) = place_object.clip_depth {
                writer.write_u16(clip_depth)?;
            }

            if place_object_version >= 3 {
                if let Some(filters) = &place_object.filters {
                    writer.write_filters(filters)?;
                }

                if let Some(blend_mode) = place_object.blend_mode {
                    writer.write_blend_mode(blend_mode)?;
                }

                if let Some(is_bitmap_cached) = place_object.is_bitmap_cached {
                    writer.write_u8(if is_bitmap_cached { 1 } else { 0 })?;
                }

                if let Some(is_visible) = place_object.is_visible {
                    writer.write_u8(if is_visible { 1 } else { 0 })?;
                }

                if let Some(background_color) = place_object.background_color {
                    writer.write_rgba(background_color)?;
                }
            }

            if let Some(clip_actions) = &place_object.clip_actions {
                writer.write_clip_actions(clip_actions)?;
            }

            // PlaceObject4 adds some embedded AMF data per instance.
            if place_object_version >= 4
                && let Some(data) = place_object.amf_data
            {
                writer.output.write_all(data)?;
            }
        }
        let tag_code = match place_object_version {
            2 => TagCode::PlaceObject2,
            3 => TagCode::PlaceObject3,
            4 => TagCode::PlaceObject4,
            _ => return Err(Error::invalid_data("Invalid PlaceObject version.")),
        };
        self.write_tag_header(tag_code, buf.len())?;
        self.output.write_all(&buf)?;
        Ok(())
    }

    fn write_drop_shadow_filter(&mut self, filter: &DropShadowFilter) -> Result<()> {
        self.write_rgba(filter.color)?;
        self.write_fixed16(filter.blur_x)?;
        self.write_fixed16(filter.blur_y)?;
        self.write_fixed16(filter.angle)?;
        self.write_fixed16(filter.distance)?;
        self.write_fixed8(filter.strength)?;
        self.write_u8(filter.flags.bits())?;
        Ok(())
    }

    fn write_blur_filter(&mut self, filter: &BlurFilter) -> Result<()> {
        self.write_fixed16(filter.blur_x)?;
        self.write_fixed16(filter.blur_y)?;
        self.write_u8(filter.flags.bits())?;
        Ok(())
    }

    fn write_glow_filter(&mut self, filter: &GlowFilter) -> Result<()> {
        self.write_rgba(filter.color)?;
        self.write_fixed16(filter.blur_x)?;
        self.write_fixed16(filter.blur_y)?;
        self.write_fixed8(filter.strength)?;
        self.write_u8(filter.flags.bits())?;
        Ok(())
    }

    fn write_bevel_filter(&mut self, filter: &BevelFilter) -> Result<()> {
        // Note that the color order is wrong in the spec, it's highlight then shadow.
        self.write_rgba(filter.highlight_color)?;
        self.write_rgba(filter.shadow_color)?;
        self.write_fixed16(filter.blur_x)?;
        self.write_fixed16(filter.blur_y)?;
        self.write_fixed16(filter.angle)?;
        self.write_fixed16(filter.distance)?;
        self.write_fixed8(filter.strength)?;
        self.write_u8(filter.flags.bits())?;
        Ok(())
    }

    fn write_gradient_filter(&mut self, filter: &GradientFilter) -> Result<()> {
        let num_colors = u8::try_from(filter.colors.len())
            .map_err(|_| Error::invalid_data("Gradient filter has more than 255 colors"))?;
        self.write_u8(num_colors)?;
        for gradient_record in &filter.colors {
            self.write_rgba(gradient_record.color)?;
        }
        for gradient_record in &filter.colors {
            self.write_u8(gradient_record.ratio)?;
        }
        self.write_fixed16(filter.blur_x)?;
        self.write_fixed16(filter.blur_y)?;
        self.write_fixed16(filter.angle)?;
        self.write_fixed16(filter.distance)?;
        self.write_fixed8(filter.strength)?;
        self.write_u8(filter.flags.bits())?;
        Ok(())
    }

    fn write_convolution_filter(&mut self, filter: &ConvolutionFilter) -> Result<()> {
        self.write_u8(filter.num_matrix_cols)?;
        self.write_u8(filter.num_matrix_rows)?;
        self.write_f32(filter.divisor)?;
        self.write_f32(filter.bias)?;
        for val in &filter.matrix {
            self.write_f32(*val)?;
        }
        self.write_rgba(filter.default_color)?;
        self.write_u8(filter.flags.bits())?;
        Ok(())
    }

    fn write_color_matrix_filter(&mut self, filter: &ColorMatrixFilter) -> Result<()> {
        for m in filter.matrix {
            self.write_f32(m)?;
        }
        Ok(())
    }

    fn write_filters(&mut self, filters: &[Filter]) -> Result<()> {
        let num_filters = u8::try_from(filters.len())
            .map_err(|_| Error::invalid_data("Object has more than 255 filters"))?;
        self.write_u8(num_filters)?;
        for filter in filters {
            self.write_filter(filter)?;
        }
        Ok(())
    }

    fn write_filter(&mut self, filter: &Filter) -> Result<()> {
        match filter {
            Filter::DropShadowFilter(filter) => {
                self.write_u8(0)?;
                self.write_drop_shadow_filter(filter)
            }
            Filter::BlurFilter(filter) => {
                self.write_u8(1)?;
                self.write_blur_filter(filter)
            }
            Filter::GlowFilter(filter) => {
                self.write_u8(2)?;
                self.write_glow_filter(filter)
            }
            Filter::BevelFilter(filter) => {
                self.write_u8(3)?;
                self.write_bevel_filter(filter)
            }
            Filter::GradientGlowFilter(filter) => {
                self.write_u8(4)?;
                self.write_gradient_filter(filter)
            }
            Filter::ConvolutionFilter(filter) => {
                self.write_u8(5)?;
                self.write_convolution_filter(filter)
            }
            Filter::ColorMatrixFilter(filter) => {
                self.write_u8(6)?;
                self.write_color_matrix_filter(filter)
            }
            Filter::GradientBevelFilter(filter) => {
                self.write_u8(7)?;
                self.write_gradient_filter(filter)
            }
        }
    }

    fn write_clip_actions(&mut self, clip_actions: &ClipActions) -> Result<()> {
        self.write_u16(0)?; // Reserved
        self.write_clip_event_flags(clip_actions.all_event_flags)?;
        for action in &clip_actions.records {
            self.write_clip_event_flags(action.events)?;
            let action_length =
                action.action_data.len() as u32 + if action.key_code.is_some() { 1 } else { 0 };
            self.write_u32(action_length)?;
            if let Some(k) = action.key_code {
                self.write_u8(k)?;
            }
            self.output.write_all(action.action_data)?;
        }
        if self.version <= 5 {
            self.write_u16(0)?;
        } else {
            self.write_u32(0)?;
        }
        Ok(())
    }

    fn write_clip_event_flags(&mut self, clip_events: ClipEventFlag) -> Result<()> {
        // TODO: Assert proper version.
        let bits = clip_events.bits();
        if self.version >= 6 {
            self.write_u32(bits)?;
        } else {
            // SWF19 pp. 48-50: For SWFv5, ClipEventFlags only had 2 bytes of flags.
            let bits = u16::try_from(bits)
                .map_err(|_| Error::invalid_data("Clip event flags above 16 bits require SWF 6"))?;
            self.write_u16(bits)?;
        }
        Ok(())
    }

    fn write_sound_stream_head(
        &mut self,
        stream_head: &SoundStreamHead,
        version: u8,
    ) -> Result<()> {
        let tag_code = if version >= 2 {
            TagCode::SoundStreamHead2
        } else {
            TagCode::SoundStreamHead
        };
        // MP3 compression has added latency seek field.
        let length = if stream_head.stream_format.compression == AudioCompression::Mp3 {
            6
        } else {
            4
        };
        self.write_tag_header(tag_code, length)?;
        self.write_sound_format(&stream_head.playback_format)?;
        self.write_sound_format(&stream_head.stream_format)?;
        self.write_u16(stream_head.num_samples_per_block)?;
        if stream_head.stream_format.compression == AudioCompression::Mp3 {
            self.write_i16(stream_head.latency_seek)?;
        }
        Ok(())
    }

    fn write_sound_format(&mut self, sound_format: &SoundFormat) -> Result<()> {
        let mut bits = self.bits();
        bits.write_ubits_ct::<4>(sound_format.compression as u32)?;
        bits.write_ubits_ct::<2>(match sound_format.sample_rate {
            5512 => 0,
            11025 => 1,
            22050 => 2,
            44100 => 3,
            _ => return Err(Error::invalid_data("Invalid sample rate.")),
        })?;
        bits.write_bit(sound_format.is_16_bit)?;
        bits.write_bit(sound_format.is_stereo)?;
        Ok(())
    }

    fn write_button_sound(&mut self, sound: Option<&ButtonSound>) -> Result<()> {
        match sound {
            // A sound ID of 0 can't be encoded with sound info, it would be
            // read back as no sound followed by the info as the next sound ID.
            Some((0, _)) => {
                return Err(Error::invalid_data(
                    "Button sound with ID 0 can't be encoded",
                ));
            }
            Some((id, sound_info)) => {
                self.write_u16(*id)?;
                self.write_sound_info(sound_info)?;
            }
            None => self.write_u16(0)?,
        }
        Ok(())
    }

    fn write_sound_info(&mut self, sound_info: &SoundInfo) -> Result<()> {
        let flags = ((sound_info.event as u8) << 4)
            | if sound_info.in_sample.is_some() {
                0b1
            } else {
                0
            }
            | if sound_info.out_sample.is_some() {
                0b10
            } else {
                0
            }
            | if sound_info.num_loops > 1 { 0b100 } else { 0 }
            | if sound_info.envelope.is_some() {
                0b1000
            } else {
                0
            };
        self.write_u8(flags)?;
        if let Some(n) = sound_info.in_sample {
            self.write_u32(n)?;
        }
        if let Some(n) = sound_info.out_sample {
            self.write_u32(n)?;
        }
        if sound_info.num_loops > 1 {
            self.write_u16(sound_info.num_loops)?;
        }
        if let Some(ref envelope) = sound_info.envelope {
            let num_points = u8::try_from(envelope.len())
                .map_err(|_| Error::invalid_data("Sound envelope has more than 255 points"))?;
            self.write_u8(num_points)?;
            for point in envelope {
                self.write_u32(point.sample)?;
                self.write_u16((point.left_volume * 32768f32) as u16)?;
                self.write_u16((point.right_volume * 32768f32) as u16)?;
            }
        }
        Ok(())
    }

    fn write_define_font_info(&mut self, font_info: &FontInfo) -> Result<()> {
        let use_wide_codes = font_info.flags.contains(FontInfoFlag::HAS_WIDE_CODES);

        let len = font_info.name.len()
            + if use_wide_codes { 2 } else { 1 } * font_info.code_table.len()
            + if font_info.version >= 2 { 1 } else { 0 }
            + 4;

        let tag_id = if font_info.version == 1 {
            TagCode::DefineFontInfo
        } else {
            TagCode::DefineFontInfo2
        };
        self.write_tag_header(tag_id, len)?;
        self.write_u16(font_info.id)?;

        // SWF19 has ANSI and Shift-JIS backwards?
        let name_len = u8::try_from(font_info.name.len())
            .map_err(|_| Error::invalid_data("Font info name is longer than 255 bytes"))?;
        self.write_u8(name_len)?;
        self.output.write_all(font_info.name.as_bytes())?;

        self.write_u8(font_info.flags.bits())?;

        // TODO(Herschel): Assert language is unknown for v1.
        if font_info.version >= 2 {
            self.write_language(font_info.language)?;
        }
        for &code in &font_info.code_table {
            if use_wide_codes {
                self.write_u16(code)?;
            } else {
                let code = u8::try_from(code).map_err(|_| {
                    Error::invalid_data("Font info codes above 255 require wide codes")
                })?;
                self.write_u8(code)?;
            }
        }
        Ok(())
    }

    fn write_define_binary_data(&mut self, binary_data: &DefineBinaryData) -> Result<()> {
        self.write_tag_header(TagCode::DefineBinaryData, binary_data.data.len() + 6)?;
        self.write_u16(binary_data.id)?;
        self.write_u32(0)?; // Reserved
        self.output.write_all(binary_data.data)?;
        Ok(())
    }

    fn write_define_text(&mut self, text: &Text, version: u8) -> Result<()> {
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, self.version);
            writer.write_character_id(text.id)?;
            writer.write_rectangle(&text.bounds)?;
            writer.write_matrix(&text.matrix)?;
            let num_glyph_bits = text
                .records
                .iter()
                .flat_map(|r| r.glyphs.iter().map(|g| count_ubits(g.index)))
                .max()
                .unwrap_or(0);
            let num_advance_bits = text
                .records
                .iter()
                .flat_map(|r| r.glyphs.iter().map(|g| count_sbits(g.advance)))
                .max()
                .unwrap_or(0);
            writer.write_u8(num_glyph_bits as u8)?;
            writer.write_u8(num_advance_bits as u8)?;

            for record in &text.records {
                let flags = 0b10000000
                    | if record.font_id.is_some() { 0b1000 } else { 0 }
                    | if record.color.is_some() { 0b100 } else { 0 }
                    | if record.y_offset.is_some() { 0b10 } else { 0 }
                    | if record.x_offset.is_some() { 0b1 } else { 0 };
                writer.write_u8(flags)?;
                if let Some(id) = record.font_id {
                    writer.write_character_id(id)?;
                }
                if let Some(color) = record.color {
                    if version == 1 {
                        writer.write_rgb(color)?;
                    } else {
                        writer.write_rgba(color)?;
                    }
                }
                if let Some(x) = record.x_offset {
                    writer.write_i16(x.get() as i16)?; // TODO(Herschel): Handle overflow.
                }
                if let Some(y) = record.y_offset {
                    writer.write_i16(y.get() as i16)?;
                }
                if let Some(height) = record.height {
                    writer.write_u16(height.get() as u16)?;
                }
                let num_glyphs = u8::try_from(record.glyphs.len())
                    .map_err(|_| Error::invalid_data("Text record has more than 255 glyphs"))?;
                writer.write_u8(num_glyphs)?;
                let mut bits = writer.bits();
                for glyph in &record.glyphs {
                    bits.write_ubits(num_glyph_bits, glyph.index)?;
                    bits.write_sbits(num_advance_bits, glyph.advance)?;
                }
            }
            writer.write_u8(0)?; // End of text records.
        }
        if version == 1 {
            self.write_tag_header(TagCode::DefineText, buf.len())?;
        } else {
            self.write_tag_header(TagCode::DefineText2, buf.len())?;
        }
        self.output.write_all(&buf)?;
        Ok(())
    }

    fn write_define_edit_text(&mut self, edit_text: &EditText) -> Result<()> {
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, self.version);
            writer.write_character_id(edit_text.id)?;
            writer.write_rectangle(&edit_text.bounds)?;
            writer.write_u16(edit_text.flags.bits())?;

            if let Some(font_id) = edit_text.font_id() {
                writer.write_character_id(font_id)?;
            }

            // TODO(Herschel): Check SWF version.
            if let Some(class) = edit_text.font_class() {
                writer.write_string(class)?;
            }

            if let Some(height) = edit_text.height() {
                writer.write_u16(height.get() as u16)?
            }

            if let Some(color) = edit_text.color() {
                writer.write_rgba(color)?
            }

            if let Some(len) = edit_text.max_length() {
                writer.write_u16(len)?;
            }

            if let Some(layout) = edit_text.layout() {
                writer.write_u8(layout.align as u8)?;
                writer.write_u16(layout.left_margin.get() as u16)?; // TODO: Handle overflow
                writer.write_u16(layout.right_margin.get() as u16)?;
                writer.write_u16(layout.indent.get() as u16)?;
                writer.write_i16(layout.leading.get() as i16)?;
            }

            writer.write_string(edit_text.variable_name)?;

            if let Some(text) = edit_text.initial_text() {
                writer.write_string(text)?;
            }
        }

        self.write_tag_header(TagCode::DefineEditText, buf.len())?;
        self.output.write_all(&buf)?;
        Ok(())
    }

    fn write_define_video_stream(&mut self, video: &DefineVideoStream) -> Result<()> {
        self.write_tag_header(TagCode::DefineVideoStream, 10)?;
        self.write_character_id(video.id)?;
        self.write_u16(video.num_frames)?;
        self.write_u16(video.width)?;
        self.write_u16(video.height)?;
        self.write_u8(((video.deblocking as u8) << 1) | if video.is_smoothed { 0b1 } else { 0 })?;
        self.write_u8(video.codec as u8)?;
        Ok(())
    }

    fn write_product_info(&mut self, product_info: &ProductInfo) -> Result<()> {
        self.write_tag_header(TagCode::ProductInfo, 26)?;
        self.write_u32(product_info.product_id)?;
        self.write_u32(product_info.edition)?;
        self.write_u8(product_info.major_version)?;
        self.write_u8(product_info.minor_version)?;
        self.write_u64(product_info.build_number)?;
        self.write_u64(product_info.compilation_date)?;
        Ok(())
    }

    fn write_debug_id(&mut self, debug_id: &DebugId) -> Result<()> {
        self.write_tag_header(TagCode::DebugId, debug_id.len())?;
        self.output.write_all(debug_id)?;
        Ok(())
    }

    fn write_name_character(&mut self, name_character: &NameCharacter) -> Result<()> {
        self.write_tag_header(TagCode::NameCharacter, 3 + name_character.name.len())?;
        self.write_character_id(name_character.id)?;
        self.write_string(name_character.name)?;
        Ok(())
    }

    pub(crate) fn write_tag_header(&mut self, tag_code: TagCode, length: usize) -> Result<()> {
        self.write_tag_code_and_length(tag_code as u16, length)
    }

    fn write_tag_code_and_length(&mut self, tag_code: u16, length: usize) -> Result<()> {
        if tag_code > 0b11_1111_1111 {
            return Err(Error::invalid_data("Tag code doesn't fit in 10 bits"));
        }
        let length = u32::try_from(length)
            .map_err(|_| Error::invalid_data("Tag length doesn't fit in 32 bits"))?;
        let mut tag_code_and_length = tag_code << 6;
        if length < 0b111111 {
            tag_code_and_length |= length as u16;
            self.write_u16(tag_code_and_length)?;
        } else {
            tag_code_and_length |= 0b111111;
            self.write_u16(tag_code_and_length)?;
            self.write_u32(length)?;
        }
        Ok(())
    }

    fn write_tag_list(&mut self, tags: &[Tag]) -> Result<()> {
        // TODO: Better error handling. Can skip errored tags, unless EOF.
        for tag in tags {
            self.write_tag(tag)?;
        }
        // Implicit end tag.
        self.write_tag(&Tag::End)?;
        Ok(())
    }
}

pub(crate) fn count_ubits(n: u32) -> u32 {
    32 - n.leading_zeros()
}

pub(crate) fn count_sbits(n: i32) -> u32 {
    if n == 0 {
        0
    } else if n == -1 {
        1
    } else if n < 0 {
        count_ubits((!n) as u32) + 1
    } else {
        count_ubits(n as u32) + 1
    }
}

pub(crate) fn count_sbits_twips(n: Twips) -> u32 {
    count_sbits(n.get())
}

pub(crate) fn count_fbits(n: Fixed16) -> u32 {
    count_sbits(n.get())
}

#[cfg(test)]
#[expect(clippy::unusual_byte_groupings)]
mod tests {
    use super::*;
    use crate::test_data;

    #[test]
    fn write_swfs() {
        fn write_dummy_swf(compression: Compression) -> Result<()> {
            let mut buf = Vec::new();
            let header = Header {
                compression,
                version: 13,
                stage_size: Rectangle {
                    x_min: Twips::ZERO,
                    x_max: Twips::from_pixels(640.0),
                    y_min: Twips::ZERO,
                    y_max: Twips::from_pixels(480.0),
                },
                frame_rate: Fixed8::from_f32(60.0),
                num_frames: 1,
            };
            write_swf(&header, &[], &mut buf)?;
            Ok(())
        }
        assert!(
            write_dummy_swf(Compression::None).is_ok(),
            "Failed to write uncompressed SWF."
        );
        assert!(
            write_dummy_swf(Compression::Zlib).is_ok(),
            "Failed to write zlib SWF."
        );
        if cfg!(feature = "lzma") {
            assert!(
                write_dummy_swf(Compression::Lzma).is_ok(),
                "Failed to write LZMA SWF."
            );
        }
    }

    #[test]
    fn write_fixed8() {
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, 1);
            writer.write_fixed8(Fixed8::ZERO).unwrap();
            writer.write_fixed8(Fixed8::ONE).unwrap();
            writer.write_fixed8(Fixed8::from_f32(6.5)).unwrap();
            writer.write_fixed8(Fixed8::from_f32(-20.75)).unwrap();
        }
        assert_eq!(
            buf,
            [
                0b00000000, 0b00000000, 0b00000000, 0b00000001, 0b10000000, 0b00000110, 0b01000000,
                0b11101011
            ]
        );
    }

    #[test]
    fn write_encoded_u32() {
        fn write_to_buf(n: u32) -> Vec<u8> {
            let mut buf = Vec::new();
            {
                let mut writer = Writer::new(&mut buf, 1);
                writer.write_encoded_u32(n).unwrap();
            }
            buf
        }

        assert_eq!(write_to_buf(0), [0]);
        assert_eq!(write_to_buf(2), [2]);
        assert_eq!(write_to_buf(129), [0b1_0000001, 0b0_0000001]);
        assert_eq!(
            write_to_buf(0b1100111_0000001_0000001),
            [0b1_0000001, 0b1_0000001, 0b0_1100111]
        );
        assert_eq!(
            write_to_buf(0b1111_0000000_0000000_0000000_0000000u32),
            [
                0b1_0000000,
                0b1_0000000,
                0b1_0000000,
                0b1_0000000,
                0b0000_1111
            ]
        );
    }

    #[test]
    fn write_bit() {
        let out_bits = [
            false, true, false, true, false, true, false, true, false, false, true, false, false,
            true, false, true,
        ];
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, 1);
            let mut bits = writer.bits();
            for b in &out_bits {
                bits.write_bit(*b).unwrap();
            }
        }
        assert_eq!(buf, [0b01010101, 0b00100101]);
    }

    #[test]
    fn write_ubits_ct() {
        const NUM_BITS: u32 = 2;
        let nums = [1, 1, 1, 1, 0, 2, 1, 1];
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, 1);
            let mut bits = writer.bits();
            for n in &nums {
                bits.write_ubits_ct::<NUM_BITS>(*n).unwrap();
            }
        }
        assert_eq!(buf, [0b01010101, 0b00100101]);
    }

    #[test]
    fn write_ubits() {
        let num_bits = 2;
        let nums = [1, 1, 1, 1, 0, 2, 1, 1];
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, 1);
            let mut bits = writer.bits();
            for n in &nums {
                bits.write_ubits(num_bits, *n).unwrap();
            }
        }
        assert_eq!(buf, [0b01010101, 0b00100101]);
    }

    #[test]
    fn write_sbits() {
        let num_bits = 2;
        let nums = [1, 1, 1, 1, 0, -2, 1, 1];
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, 1);
            let mut bits = writer.bits();
            for n in &nums {
                bits.write_sbits(num_bits, *n).unwrap();
            }
        }
        assert_eq!(buf, [0b01010101, 0b00100101]);
    }

    #[test]
    fn write_fbits() {
        let num_bits = 18;
        let nums = [1.0, -1.0];
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, 1);
            let mut bits = writer.bits();
            for n in &nums {
                bits.write_fbits(num_bits, Fixed16::from_f32(*n)).unwrap();
            }
        }
        assert_eq!(
            buf,
            [
                0b01_000000,
                0b00000000,
                0b00_11_0000,
                0b00000000,
                0b0000_0000
            ]
        );
    }

    #[test]
    fn count_ubits() {
        assert_eq!(super::count_ubits(0), 0);
        assert_eq!(super::count_ubits(1u32), 1);
        assert_eq!(super::count_ubits(2u32), 2);
        assert_eq!(super::count_ubits(0b_00111101_00000000u32), 14);
    }

    #[test]
    fn count_sbits() {
        assert_eq!(super::count_sbits(0), 0);
        assert_eq!(super::count_sbits(1), 2);
        assert_eq!(super::count_sbits(2), 3);
        assert_eq!(super::count_sbits(0b_00111101_00000000), 15);

        assert_eq!(super::count_sbits(-1), 1);
        assert_eq!(super::count_sbits(-2), 2);
        assert_eq!(super::count_sbits(-0b_00110101_01010101), 15);
    }

    #[test]
    fn write_c_string() {
        {
            let mut buf = Vec::new();
            {
                // TODO: What if I use a cursor instead of buf ?
                let mut writer = Writer::new(&mut buf, 1);
                writer.write_string("Hello!".into()).unwrap();
            }
            assert_eq!(buf, "Hello!\0".bytes().collect::<Vec<_>>());
        }

        {
            let mut buf = Vec::new();
            {
                // TODO: What if I use a cursor instead of buf ?
                let mut writer = Writer::new(&mut buf, 1);
                writer.write_string("😀😂!🐼".into()).unwrap();
            }
            assert_eq!(buf, "😀😂!🐼\0".bytes().collect::<Vec<_>>());
        }
    }

    #[test]
    fn write_rectangle_zero() {
        let rectangle = Rectangle {
            x_min: Twips::ZERO,
            y_min: Twips::ZERO,
            x_max: Twips::ZERO,
            y_max: Twips::ZERO,
        };
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, 1);
            writer.write_rectangle(&rectangle).unwrap();
        }
        assert_eq!(buf, [0]);
    }

    #[test]
    fn write_rectangle_signed() {
        let rectangle = Rectangle {
            x_min: -Twips::ONE_PX,
            x_max: Twips::ONE_PX,
            y_min: -Twips::ONE_PX,
            y_max: Twips::ONE_PX,
        };
        let mut buf = Vec::new();
        {
            let mut writer = Writer::new(&mut buf, 1);
            writer.write_rectangle(&rectangle).unwrap();
        }
        assert_eq!(buf, [0b_00110_101, 0b100_01010, 0b0_101100_0, 0b_10100_000]);
    }

    #[test]
    fn write_color() {
        {
            let color = Color {
                r: 1,
                g: 128,
                b: 255,
                a: 255,
            };
            let mut buf = Vec::new();
            {
                let mut writer = Writer::new(&mut buf, 1);
                writer.write_rgb(color).unwrap();
            }
            assert_eq!(buf, [1, 128, 255]);
        }
        {
            let color = Color {
                r: 1,
                g: 2,
                b: 3,
                a: 11,
            };
            let mut buf = Vec::new();
            {
                let mut writer = Writer::new(&mut buf, 1);
                writer.write_rgba(color).unwrap();
            }
            assert_eq!(buf, [1, 2, 3, 11]);
        }
    }

    #[test]
    fn write_matrix() {
        fn write_to_buf(m: &Matrix) -> Vec<u8> {
            let mut buf = Vec::new();
            {
                let mut writer = Writer::new(&mut buf, 1);
                writer.write_matrix(m).unwrap();
            }
            buf
        }

        let m = Matrix::IDENTITY;
        assert_eq!(write_to_buf(&m), [0]);
    }

    #[test]
    fn write_shape_new_styles() {
        use crate::read::Reader;

        let style_change = StyleChangeData {
            move_to: None,
            fill_style_0: None,
            fill_style_1: None,
            line_style: None,
            new_styles: None,
        };
        let records = vec![
            ShapeRecord::StyleChange(Box::new(StyleChangeData {
                new_styles: Some(ShapeStyles {
                    fill_styles: vec![FillStyle::Color(Color::BLACK); 2],
                    line_styles: vec![LineStyle::new()],
                }),
                ..style_change.clone()
            })),
            ShapeRecord::StyleChange(Box::new(StyleChangeData {
                fill_style_0: Some(2),
                line_style: Some(1),
                ..style_change.clone()
            })),
        ];
        // New styles of a glyph don't affect the next one.
        let glyphs = vec![
            records.clone(),
            vec![ShapeRecord::StyleChange(Box::new(StyleChangeData {
                fill_style_0: Some(1),
                ..style_change
            }))],
        ];

        let shape = |version| {
            Tag::DefineShape(Box::new(Shape {
                version,
                id: 1,
                shape_bounds: Default::default(),
                edge_bounds: Default::default(),
                // Not written below DefineShape4, read as this.
                flags: ShapeFlag::HAS_NON_SCALING_STROKES,
                styles: ShapeStyles {
                    fill_styles: vec![],
                    line_styles: vec![],
                },
                shape: records.clone(),
            }))
        };
        let morph_shape = |version| {
            let shape = |shape| MorphShape {
                shape_bounds: Default::default(),
                edge_bounds: Default::default(),
                fill_styles: vec![],
                line_styles: vec![],
                shape,
            };
            Tag::DefineMorphShape(Box::new(DefineMorphShape {
                version,
                id: 1,
                // Not written below DefineMorphShape2, read as this.
                flags: DefineMorphShapeFlag::HAS_NON_SCALING_STROKES,
                start: shape(records.clone()),
                end: shape(vec![]),
            }))
        };
        let font = Tag::DefineFont(Font1 {
            id: 1,
            glyphs: glyphs.clone(),
        });
        let font_2 = Tag::DefineFont2(Box::new(Font2 {
            glyphs: glyphs
                .into_iter()
                .zip(0..)
                .map(|(shape_records, code)| Glyph {
                    shape_records,
                    code,
                    advance: 0,
                    bounds: None,
                })
                .collect(),
            ..font_with_glyphs(FontFlag::empty(), 0)
        }));

        for tag in [
            shape(1),
            shape(2),
            shape(3),
            shape(4),
            morph_shape(1),
            morph_shape(2),
            font,
            font_2,
        ] {
            let mut buf = Vec::new();
            super::write_tag(&tag, 10, &mut buf).unwrap();
            assert_eq!(Reader::new(&buf, 10).read_tag().unwrap(), tag);
        }
    }

    #[test]
    fn write_kerning_adjustment_out_of_range() {
        use crate::error::Error;

        let write = |adjustment: i32| {
            let mut font = font_with_glyphs(FontFlag::HAS_LAYOUT, 2);
            font.layout.as_mut().unwrap().kerning[0].adjustment = Twips::new(adjustment);
            let tag = Tag::DefineFont2(Box::new(font));
            let mut buf = Vec::new();
            super::write_tag(&tag, 10, &mut buf)
        };

        // Kerning adjustments are signed 16-bit values, so larger and smaller ones were
        // silently truncated.
        for adjustment in [i32::from(i16::MAX) + 1, i32::from(i16::MIN) - 1] {
            let err = write(adjustment).unwrap_err();
            match err {
                Error::InvalidData(message) => assert_eq!(
                    message, "Kerning adjustment doesn't fit in 16 bits",
                    "adjustment {adjustment}"
                ),
                err => panic!("unexpected error for {adjustment}: {err:?}"),
            }
        }

        // The boundary values are representable.
        for adjustment in [i32::from(i16::MIN), i32::from(i16::MAX)] {
            write(adjustment).unwrap();
        }
    }

    #[test]
    fn write_tags() {
        for (swf_version, tag, expected_tag_bytes) in test_data::tag_tests() {
            let mut written_tag_bytes = Vec::new();
            Writer::new(&mut written_tag_bytes, swf_version)
                .write_tag(&tag)
                .unwrap();
            assert_eq!(
                written_tag_bytes, expected_tag_bytes,
                "Error reading tag.\nTag:\n{tag:?}\n\nWrote:\n{written_tag_bytes:?}\n\nExpected:\n{expected_tag_bytes:?}",
            );
        }
    }

    #[test]
    fn write_shape_edge_out_of_range() {
        use crate::read::Reader;

        let write = |record: &ShapeRecord| {
            let tag = Tag::DefineShape(Box::new(Shape {
                version: 4,
                id: 1,
                shape_bounds: Default::default(),
                edge_bounds: Default::default(),
                flags: ShapeFlag::empty(),
                styles: ShapeStyles {
                    fill_styles: vec![],
                    line_styles: vec![],
                },
                shape: vec![record.clone()],
            }));
            let mut buf = Vec::new();
            super::write_tag(&tag, 10, &mut buf)?;
            assert_eq!(Reader::new(&buf, 10).read_tag().unwrap(), tag);
            Ok(())
        };

        // Puts the value in each of the deltas.
        let edges = |value| {
            let value = Twips::new(value);
            let one = Twips::new(1);
            let straight = |dx, dy| ShapeRecord::StraightEdge {
                delta: PointDelta::new(dx, dy),
            };
            let curved = |cx, cy, ax, ay| ShapeRecord::CurvedEdge {
                control_delta: PointDelta::new(cx, cy),
                anchor_delta: PointDelta::new(ax, ay),
            };
            [
                straight(value, Twips::ZERO),
                straight(Twips::ZERO, value),
                straight(value, one),
                straight(one, value),
                curved(value, one, one, one),
                curved(one, value, one, one),
                curved(one, one, value, one),
                curved(one, one, one, value),
            ]
        };

        for value in [65535, -65536] {
            for edge in edges(value) {
                write(&edge).unwrap();
            }
        }

        for value in [65536, -65537, i32::MAX, i32::MIN] {
            for edge in edges(value) {
                assert!(
                    matches!(write(&edge), Err(Error::InvalidData(_))),
                    "{edge:?}"
                );
            }
        }
    }

    /// Style counts of 0xff are followed by an extended count in all shape versions.
    #[test]
    fn shape_extended_style_counts() {
        for version in 1..=4 {
            let tag = Tag::DefineShape(Box::new(Shape {
                version,
                id: 1,
                shape_bounds: Default::default(),
                edge_bounds: Default::default(),
                // Not written below DefineShape4, read as this.
                flags: ShapeFlag::HAS_NON_SCALING_STROKES,
                styles: ShapeStyles {
                    fill_styles: vec![FillStyle::Color(Color::BLACK); 300],
                    line_styles: vec![LineStyle::new(); 300],
                },
                shape: vec![],
            }));
            let mut buf = Vec::new();
            Writer::new(&mut buf, 10).write_tag(&tag).unwrap();
            let read_tag = crate::read::Reader::new(&buf, 10).read_tag().unwrap();
            assert_eq!(read_tag, tag, "DefineShape version {version}");
        }
    }

    #[test]
    fn write_gradient_too_many_records() {
        use crate::read::Reader;

        let fill_styles = |num_records| {
            vec![FillStyle::LinearGradient(Gradient {
                matrix: Matrix::IDENTITY,
                spread: GradientSpread::Reflect,
                interpolation: GradientInterpolation::LinearRgb,
                records: vec![
                    GradientRecord {
                        ratio: 100,
                        color: Color::BLACK,
                    };
                    num_records
                ],
            })]
        };
        let shape = |num_records| {
            Tag::DefineShape(Box::new(Shape {
                version: 4,
                id: 1,
                shape_bounds: Default::default(),
                edge_bounds: Default::default(),
                flags: ShapeFlag::empty(),
                styles: ShapeStyles {
                    fill_styles: fill_styles(num_records),
                    line_styles: vec![],
                },
                shape: vec![],
            }))
        };
        let morph_shape = |num_records| {
            let shape = MorphShape {
                shape_bounds: Default::default(),
                edge_bounds: Default::default(),
                fill_styles: fill_styles(num_records),
                line_styles: vec![],
                shape: vec![],
            };
            Tag::DefineMorphShape(Box::new(DefineMorphShape {
                version: 2,
                id: 1,
                flags: DefineMorphShapeFlag::empty(),
                start: shape.clone(),
                end: shape,
            }))
        };

        for tag in [shape(15), morph_shape(15)] {
            let mut buf = Vec::new();
            super::write_tag(&tag, 10, &mut buf).unwrap();
            assert_eq!(Reader::new(&buf, 10).read_tag().unwrap(), tag);
        }

        for tag in [shape(16), morph_shape(16)] {
            let result = super::write_tag(&tag, 10, Vec::new());
            assert!(matches!(result, Err(Error::InvalidData(_))));
        }
    }

    #[test]
    fn write_button_sound_zero_id() {
        let tag = Tag::DefineButtonSound(Box::new(ButtonSounds {
            id: 3,
            over_to_up_sound: Some((
                0,
                SoundInfo {
                    event: SoundEvent::Event,
                    in_sample: None,
                    out_sample: None,
                    num_loops: 1,
                    envelope: None,
                },
            )),
            up_to_over_sound: None,
            over_to_down_sound: None,
            down_to_over_sound: None,
        }));
        let mut buf = Vec::new();
        Writer::new(&mut buf, 2).write_tag(&tag).unwrap_err();
    }

    #[test]
    fn write_line_width_out_of_range() {
        use crate::read::Reader;

        let line_styles = |width| vec![LineStyle::new().with_width(Twips::new(width))];
        let shape = |version, width| {
            Tag::DefineShape(Box::new(Shape {
                version,
                id: 1,
                shape_bounds: Default::default(),
                edge_bounds: Default::default(),
                // Not written below DefineShape4, read as this.
                flags: ShapeFlag::HAS_NON_SCALING_STROKES,
                styles: ShapeStyles {
                    fill_styles: vec![],
                    line_styles: line_styles(width),
                },
                shape: vec![],
            }))
        };
        let morph_shape = |version, start_width, end_width| {
            let shape = |width| MorphShape {
                shape_bounds: Default::default(),
                edge_bounds: Default::default(),
                fill_styles: vec![],
                line_styles: line_styles(width),
                shape: vec![],
            };
            Tag::DefineMorphShape(Box::new(DefineMorphShape {
                version,
                id: 1,
                // Not written below DefineMorphShape2, read as this.
                flags: DefineMorphShapeFlag::HAS_NON_SCALING_STROKES,
                start: shape(start_width),
                end: shape(end_width),
            }))
        };
        // Puts the width in each of the line styles.
        let tags = |width| {
            [
                shape(1, width),
                shape(4, width),
                morph_shape(1, width, 1),
                morph_shape(1, 1, width),
                morph_shape(2, width, 1),
                morph_shape(2, 1, width),
            ]
        };

        for width in [0, 0xFFFF] {
            for tag in tags(width) {
                let mut buf = Vec::new();
                super::write_tag(&tag, 10, &mut buf).unwrap();
                assert_eq!(Reader::new(&buf, 10).read_tag().unwrap(), tag);
            }
        }

        for width in [-1, 0x10000] {
            for tag in tags(width) {
                let result = super::write_tag(&tag, 10, Vec::new());
                assert!(matches!(result, Err(Error::InvalidData(_))), "{tag:?}");
            }
        }
    }

    #[test]
    fn write_tag_without_end() {
        let mut buf = Vec::new();
        super::write_tag(&Tag::ShowFrame, 1, &mut buf).unwrap();
        assert_eq!(buf, [0b01_000000, 0b00000000]);

        let mut buf = Vec::new();
        super::write_tag(&Tag::End, 1, &mut buf).unwrap();
        assert_eq!(buf, [0, 0]);
    }

    #[test]
    fn write_tag_code_out_of_range() {
        use crate::read::Reader;

        let tag = |tag_code| Tag::Unknown {
            tag_code,
            data: &[1, 2, 3],
        };

        let mut buf = Vec::new();
        super::write_tag(&tag(1023), 1, &mut buf).unwrap();
        assert_eq!(Reader::new(&buf, 1).read_tag().unwrap(), tag(1023));

        let result = super::write_tag(&tag(1024), 1, Vec::new());
        assert!(matches!(result, Err(Error::InvalidData(_))));
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn write_tag_length_out_of_range() {
        use crate::read::Reader;

        let mut buf = Vec::new();
        Writer::new(&mut buf, 1)
            .write_tag_header(TagCode::DoAction, 0xFFFF_FFFF)
            .unwrap();
        let (tag_code, length) = Reader::new(&buf, 1).read_tag_code_and_length().unwrap();
        assert_eq!(tag_code, TagCode::DoAction as u16);
        assert_eq!(length, 0xFFFF_FFFF);

        let result = Writer::new(Vec::new(), 1).write_tag_header(TagCode::DoAction, 0x1_0000_0000);
        assert!(matches!(result, Err(Error::InvalidData(_))));
    }

    #[test]
    fn write_tag_long_header() {
        let mut buf = Vec::new();
        let tag = Tag::Unknown {
            tag_code: 512,
            data: &[0; 100],
        };
        super::write_tag(&tag, 1, &mut buf).unwrap();
        let mut expected = vec![0b00_111111, 0b10000000, 100, 0, 0, 0];
        expected.extend_from_slice(&[0; 100]);
        assert_eq!(buf, expected);
    }

    #[test]
    fn write_tag_multiple() {
        let mut buf = Vec::new();
        super::write_tag(&Tag::ShowFrame, 1, &mut buf).unwrap();
        super::write_tag(
            &Tag::Unknown {
                tag_code: 512,
                data: &[0; 100],
            },
            1,
            &mut buf,
        )
        .unwrap();
        super::write_tag(&Tag::End, 1, &mut buf).unwrap();

        let mut expected = vec![0b01_000000, 0b00000000];
        expected.extend_from_slice(&[0b00_111111, 0b10000000, 100, 0, 0, 0]);
        expected.extend_from_slice(&[0; 100]);
        expected.extend_from_slice(&[0, 0]);
        assert_eq!(buf, expected);
    }

    #[test]
    fn write_too_many_assets() {
        use crate::read::Reader;

        let assets = |num_assets| {
            vec![
                ExportedAsset {
                    id: 1,
                    name: "a".into(),
                };
                num_assets
            ]
        };
        let tags = |num_assets| {
            [
                Tag::ExportAssets(assets(num_assets)),
                Tag::ImportAssets {
                    url: "a.swf".into(),
                    imports: assets(num_assets),
                },
                Tag::ImportAssets2 {
                    url: "a.swf".into(),
                    imports: assets(num_assets),
                },
                Tag::SymbolClass(vec![
                    SymbolClassLink {
                        id: 1,
                        class_name: "a".into(),
                    };
                    num_assets
                ]),
            ]
        };

        for tag in tags(0xFFFF) {
            let mut buf = Vec::new();
            super::write_tag(&tag, 10, &mut buf).unwrap();
            // Don't use `assert_eq`, as its message would be huge.
            assert!(Reader::new(&buf, 10).read_tag().unwrap() == tag);
        }

        for tag in tags(0x10000) {
            let result = super::write_tag(&tag, 10, Vec::new());
            assert!(matches!(result, Err(Error::InvalidData(_))));
        }
    }

    #[test]
    fn write_tag_to_buf_list() {
        {
            let mut buf = Vec::new();
            {
                let mut writer = Writer::new(&mut buf, 1);
                writer.write_tag_list(&[]).unwrap();
            }
            assert_eq!(buf, [0, 0]);
        }
        {
            let mut buf = Vec::new();
            {
                let mut writer = Writer::new(&mut buf, 1);
                writer.write_tag_list(&[Tag::ShowFrame]).unwrap();
            }
            assert_eq!(buf, [0b01_000000, 0b00000000, 0, 0]);
        }
        {
            let mut buf = Vec::new();
            {
                let mut writer = Writer::new(&mut buf, 1);
                writer
                    .write_tag_list(&[
                        Tag::Unknown {
                            tag_code: 512,
                            data: &[0; 100],
                        },
                        Tag::ShowFrame,
                    ])
                    .unwrap();
            }
            let mut expected = vec![0b00_111111, 0b10000000, 100, 0, 0, 0];
            expected.extend_from_slice(&[0; 100]);
            expected.extend_from_slice(&[0b01_000000, 0b00000000, 0, 0]);
            assert_eq!(buf, expected);
        }
    }

    #[test]
    fn write_font_3() {
        use crate::read::Reader;

        let font = Font2 {
            version: 3,
            id: 1,
            name: SwfStr::from_bytes(b"font"),
            language: Language::Unknown,
            layout: None,
            glyphs: vec![Glyph {
                shape_records: vec![
                    ShapeRecord::StraightEdge {
                        delta: PointDelta::new(Twips::ONE_PX, -Twips::ONE_PX),
                    },
                    ShapeRecord::CurvedEdge {
                        control_delta: PointDelta::new(Twips::ONE_PX, Twips::ONE_PX),
                        anchor_delta: PointDelta::new(Twips::ONE_PX, -Twips::ONE_PX),
                    },
                    ShapeRecord::StraightEdge {
                        delta: PointDelta::new(Twips::ZERO, Twips::ZERO),
                    },
                    ShapeRecord::CurvedEdge {
                        control_delta: PointDelta::new(Twips::ZERO, Twips::ZERO),
                        anchor_delta: PointDelta::new(Twips::ZERO, Twips::ZERO),
                    },
                ],
                code: 1,
                advance: 0,
                bounds: None,
            }],
            flags: FontFlag::empty(),
        };

        let mut buf = Vec::new();
        let mut writer = Writer::new(&mut buf, 13);
        writer.write_define_font_2(&font).unwrap();

        let mut reader = Reader::new(&buf, 13);
        let tag = reader.read_tag().unwrap();

        assert_eq!(tag, Tag::DefineFont2(Box::new(font)));
    }

    #[test]
    fn write_clip_event_flags_out_of_range() {
        use crate::read::Reader;

        let place_object = |all_event_flags, events| {
            Tag::PlaceObject(Box::new(PlaceObject {
                version: 2,
                action: PlaceObjectAction::Place(1),
                depth: 1,
                matrix: None,
                color_transform: None,
                ratio: None,
                name: None,
                clip_depth: None,
                class_name: None,
                filters: None,
                background_color: None,
                blend_mode: None,
                clip_actions: Some(ClipActions {
                    all_event_flags,
                    records: vec![ClipAction {
                        events,
                        key_code: None,
                        action_data: &[0],
                    }],
                }),
                has_image: false,
                is_bitmap_cached: None,
                is_visible: None,
                amf_data: None,
            }))
        };
        let assert_reads_back = |version, tag| {
            let mut buf = Vec::new();
            super::write_tag(&tag, version, &mut buf).unwrap();
            assert_eq!(Reader::new(&buf, version).read_tag().unwrap(), tag);
        };
        let assert_invalid = |version, tag| {
            let result = super::write_tag(&tag, version, Vec::new());
            assert!(matches!(result, Err(Error::InvalidData(_))));
        };

        // The last flag that fits in 16 bits, and the first one that doesn't.
        let fits = ClipEventFlag::DRAG_OVER;
        let too_large = ClipEventFlag::DRAG_OUT;

        assert_reads_back(5, place_object(fits, fits));
        assert_invalid(5, place_object(too_large, fits));
        assert_invalid(5, place_object(fits, too_large));

        assert_reads_back(6, place_object(too_large, too_large));
    }

    #[test]
    fn write_define_button_2() {
        use crate::read::Reader;

        let button = Button {
            id: 3,
            is_track_as_menu: false,
            records: vec![ButtonRecord {
                states: ButtonState::UP
                    | ButtonState::OVER
                    | ButtonState::DOWN
                    | ButtonState::HIT_TEST,
                id: 2,
                depth: 1,
                matrix: Matrix::translate(Twips::from_pixels(2.0), Twips::from_pixels(3.0)),
                color_transform: ColorTransform::default(),
                filters: vec![],
                blend_mode: BlendMode::Normal,
            }],
            actions: vec![],
        };

        let mut buf = Vec::new();
        let mut writer = Writer::new(&mut buf, 15);
        writer.write_define_button_2(&button).unwrap();

        let mut reader = Reader::new(&buf, 15);
        let tag = reader.read_tag().unwrap();

        assert_eq!(tag, Tag::DefineButton2(Box::new(button)));
    }

    fn button_with_actions<'a>(num_records: usize, actions: &[&'a [u8]]) -> Button<'a> {
        Button {
            id: 3,
            is_track_as_menu: false,
            records: vec![
                ButtonRecord {
                    states: ButtonState::UP,
                    id: 2,
                    depth: 1,
                    matrix: Matrix::IDENTITY,
                    color_transform: ColorTransform::IDENTITY,
                    filters: vec![],
                    blend_mode: BlendMode::Normal,
                };
                num_records
            ],
            actions: actions
                .iter()
                .map(|action_data| ButtonAction {
                    conditions: ButtonActionCondition::OVER_DOWN_TO_OVER_UP,
                    action_data,
                })
                .collect(),
        }
    }

    /// Writes a button, and checks that reading it back gives the same one.
    fn assert_button_2_reads_back(button: Button) {
        use crate::read::Reader;

        let mut buf = Vec::new();
        let mut writer = Writer::new(&mut buf, 15);
        writer.write_define_button_2(&button).unwrap();

        let mut reader = Reader::new(&buf, 15);
        let tag = reader.read_tag().unwrap();
        assert_eq!(tag, Tag::DefineButton2(Box::new(button)));
    }

    fn assert_button_2_is_invalid(button: Button) {
        let mut writer = Writer::new(Vec::new(), 15);
        let result = writer.write_define_button_2(&button);
        assert!(matches!(result, Err(Error::InvalidData(_))));
    }

    #[test]
    fn write_define_button_2_action_too_long() {
        // The length of an action includes its 4-byte header.
        let longest = vec![0; 0xFFFF - 4];
        let too_long = vec![0; 0xFFFF - 3];

        assert_button_2_reads_back(button_with_actions(1, &[&longest, &[0]]));
        assert_button_2_is_invalid(button_with_actions(1, &[&too_long, &[0]]));

        // The length of the last action isn't written.
        assert_button_2_reads_back(button_with_actions(1, &[&[0], &too_long]));
    }

    #[test]
    fn write_define_button_2_records_too_long() {
        // Each record takes up 7 bytes. The offset of the actions
        // also counts the end of the records and itself.
        let max_records = (0xFFFF - 3) / 7;

        assert_button_2_reads_back(button_with_actions(max_records, &[&[0]]));
        assert_button_2_is_invalid(button_with_actions(max_records + 1, &[&[0]]));

        // There's no offset without actions.
        assert_button_2_reads_back(button_with_actions(max_records + 1, &[]));
    }

    #[test]
    fn write_define_button_2_with_keycode() {
        use crate::read::Reader;

        let button = Button {
            id: 3,
            is_track_as_menu: false,
            records: vec![ButtonRecord {
                states: ButtonState::UP
                    | ButtonState::OVER
                    | ButtonState::DOWN
                    | ButtonState::HIT_TEST,
                id: 2,
                depth: 1,
                matrix: Matrix::translate(Twips::from_pixels(2.0), Twips::from_pixels(3.0)),
                color_transform: ColorTransform::default(),
                filters: vec![],
                blend_mode: BlendMode::Normal,
            }],
            actions: vec![ButtonAction {
                conditions: ButtonActionCondition::from_key_code(18),
                action_data: &[
                    150, 15, 0, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 116, 104, 105, 115, 0, 28, 150, 12,
                    0, 0, 116, 97, 98, 72, 97, 110, 100, 108, 101, 114, 0, 82, 23, 0,
                ],
            }],
        };

        let mut buf = Vec::new();
        let mut writer = Writer::new(&mut buf, 15);
        writer.write_define_button_2(&button).unwrap();

        let mut reader = Reader::new(&buf, 15);
        let tag = reader.read_tag().unwrap();

        assert_eq!(tag, Tag::DefineButton2(Box::new(button)));
    }

    #[test]
    fn write_sound_envelope_too_many_points() {
        use crate::read::Reader;

        let sound_info = |num_points| SoundInfo {
            event: SoundEvent::Event,
            in_sample: None,
            out_sample: None,
            num_loops: 1,
            envelope: Some(vec![
                SoundEnvelopePoint {
                    sample: 100,
                    left_volume: 1.0,
                    right_volume: 0.5,
                };
                num_points
            ]),
        };
        let tags = |num_points| {
            [
                Tag::StartSound(StartSound {
                    id: 1,
                    sound_info: Box::new(sound_info(num_points)),
                }),
                Tag::StartSound2 {
                    class_name: "Sound".into(),
                    sound_info: Box::new(sound_info(num_points)),
                },
                Tag::DefineButtonSound(Box::new(ButtonSounds {
                    id: 1,
                    over_to_up_sound: Some((2, sound_info(num_points))),
                    up_to_over_sound: None,
                    over_to_down_sound: None,
                    down_to_over_sound: None,
                })),
            ]
        };

        for tag in tags(255) {
            let mut buf = Vec::new();
            super::write_tag(&tag, 10, &mut buf).unwrap();
            assert_eq!(Reader::new(&buf, 10).read_tag().unwrap(), tag);
        }

        for tag in tags(256) {
            let result = super::write_tag(&tag, 10, Vec::new());
            assert!(matches!(result, Err(Error::InvalidData(_))));
        }
    }

    #[test]
    fn write_bevel_filter() {
        use crate::read::Reader;

        let filter = Filter::BevelFilter(Box::new(BevelFilter {
            shadow_color: Color {
                r: 111,
                g: 222,
                b: 33,
                a: 4,
            },
            highlight_color: Color {
                r: 10,
                g: 20,
                b: 30,
                a: 40,
            },
            blur_x: Fixed16::from_f32(3.1),
            blur_y: Fixed16::from_f32(5.5),
            angle: Fixed16::from_f32(180.0),
            distance: Fixed16::from_f32(10.8),
            strength: Fixed8::from_f32(3.1),
            flags: BevelFilterFlags::COMPOSITE_SOURCE
                | BevelFilterFlags::ON_TOP
                | BevelFilterFlags::from_passes(2),
        }));

        let mut buf = Vec::new();
        let mut writer = Writer::new(&mut buf, 15);
        writer.write_filter(&filter).unwrap();

        let mut reader = Reader::new(&buf, 15);
        let reread = reader.read_filter().unwrap();

        assert_eq!(reread, filter);
    }

    #[test]
    fn write_too_many_filters() {
        use crate::read::Reader;

        let filters = |num_filters| vec![Filter::ColorMatrixFilter(Box::default()); num_filters];
        let button = |num_filters| {
            Tag::DefineButton2(Box::new(Button {
                id: 1,
                is_track_as_menu: false,
                records: vec![ButtonRecord {
                    states: ButtonState::UP,
                    id: 2,
                    depth: 1,
                    matrix: Matrix::IDENTITY,
                    color_transform: ColorTransform::IDENTITY,
                    filters: filters(num_filters),
                    blend_mode: BlendMode::Normal,
                }],
                actions: vec![],
            }))
        };
        let place_object = |num_filters| {
            Tag::PlaceObject(Box::new(PlaceObject {
                version: 3,
                action: PlaceObjectAction::Place(1),
                depth: 1,
                matrix: None,
                color_transform: None,
                ratio: None,
                name: None,
                clip_depth: None,
                class_name: None,
                filters: Some(filters(num_filters)),
                background_color: None,
                blend_mode: None,
                clip_actions: None,
                has_image: false,
                is_bitmap_cached: None,
                is_visible: None,
                amf_data: None,
            }))
        };

        for tag in [button(255), place_object(255)] {
            let mut buf = Vec::new();
            super::write_tag(&tag, 10, &mut buf).unwrap();
            assert_eq!(Reader::new(&buf, 10).read_tag().unwrap(), tag);
        }

        for tag in [button(256), place_object(256)] {
            let result = super::write_tag(&tag, 10, Vec::new());
            assert!(matches!(result, Err(Error::InvalidData(_))));
        }
    }

    #[test]
    fn write_gradient_filter_too_many_colors() {
        use crate::read::Reader;

        let filter = |num_colors| {
            Box::new(GradientFilter {
                colors: vec![
                    GradientRecord {
                        ratio: 100,
                        color: Color::BLACK,
                    };
                    num_colors
                ],
                blur_x: Fixed16::from_f32(3.1),
                blur_y: Fixed16::from_f32(5.5),
                angle: Fixed16::from_f32(180.0),
                distance: Fixed16::from_f32(10.8),
                strength: Fixed8::from_f32(3.1),
                flags: GradientFilterFlags::COMPOSITE_SOURCE,
            })
        };

        for filter in [
            Filter::GradientGlowFilter(filter(255)),
            Filter::GradientBevelFilter(filter(255)),
        ] {
            let mut buf = Vec::new();
            Writer::new(&mut buf, 15).write_filter(&filter).unwrap();
            assert_eq!(Reader::new(&buf, 15).read_filter().unwrap(), filter);
        }

        for filter in [
            Filter::GradientGlowFilter(filter(256)),
            Filter::GradientBevelFilter(filter(256)),
        ] {
            let result = Writer::new(Vec::new(), 15).write_filter(&filter);
            assert!(matches!(result, Err(Error::InvalidData(_))));
        }
    }

    #[test]
    fn write_define_text_2() {
        use crate::read::Reader;

        let text = Text {
            id: 60,
            bounds: Rectangle {
                x_min: Twips::new(2),
                x_max: Twips::new(559),
                y_min: Twips::new(-4),
                y_max: Twips::new(76),
            },
            matrix: Matrix {
                a: Fixed16::ONE,
                b: Fixed16::ZERO,
                c: Fixed16::ZERO,
                d: Fixed16::ONE,
                tx: Twips::ZERO,
                ty: Twips::ZERO,
            },
            records: vec![TextRecord {
                font_id: Some(57),
                color: Some(Color {
                    r: 112,
                    g: 103,
                    b: 5,
                    a: 69,
                }),
                x_offset: None,
                y_offset: Some(Twips::new(76)),
                height: Some(Twips::new(100)),
                glyphs: vec![
                    GlyphEntry {
                        index: 13,
                        advance: 32,
                    },
                    GlyphEntry {
                        index: 2,
                        advance: 38,
                    },
                    GlyphEntry {
                        index: 8,
                        advance: 41,
                    },
                    GlyphEntry {
                        index: 6,
                        advance: 18,
                    },
                    GlyphEntry {
                        index: 7,
                        advance: 33,
                    },
                    GlyphEntry {
                        index: 7,
                        advance: 33,
                    },
                    GlyphEntry {
                        index: 2,
                        advance: 38,
                    },
                    GlyphEntry {
                        index: 0,
                        advance: 19,
                    },
                    GlyphEntry {
                        index: 6,
                        advance: 18,
                    },
                    GlyphEntry {
                        index: 3,
                        advance: 35,
                    },
                    GlyphEntry {
                        index: 4,
                        advance: 37,
                    },
                    GlyphEntry {
                        index: 0,
                        advance: 19,
                    },
                    GlyphEntry {
                        index: 1,
                        advance: 23,
                    },
                    GlyphEntry {
                        index: 0,
                        advance: 19,
                    },
                    GlyphEntry {
                        index: 7,
                        advance: 33,
                    },
                    GlyphEntry {
                        index: 5,
                        advance: 39,
                    },
                    GlyphEntry {
                        index: 10,
                        advance: 40,
                    },
                ],
            }],
        };

        let mut buf = Vec::new();
        let mut writer = Writer::new(&mut buf, 4);
        writer.write_define_text(&text, 2).unwrap();

        let mut reader = Reader::new(&buf, 4);
        let reread = reader.read_tag().unwrap();

        assert_eq!(reread, Tag::DefineText2(Box::new(text)));
    }

    #[test]
    fn write_define_text_too_many_glyphs() {
        use crate::read::Reader;

        let text = |num_glyphs| {
            Box::new(Text {
                id: 1,
                bounds: Rectangle::default(),
                matrix: Matrix::IDENTITY,
                records: vec![TextRecord {
                    font_id: None,
                    color: None,
                    x_offset: None,
                    y_offset: None,
                    height: None,
                    glyphs: vec![
                        GlyphEntry {
                            index: 1,
                            advance: 20,
                        };
                        num_glyphs
                    ],
                }],
            })
        };

        for tag in [Tag::DefineText(text(255)), Tag::DefineText2(text(255))] {
            let mut buf = Vec::new();
            super::write_tag(&tag, 10, &mut buf).unwrap();
            assert_eq!(Reader::new(&buf, 10).read_tag().unwrap(), tag);
        }

        for tag in [Tag::DefineText(text(256)), Tag::DefineText2(text(256))] {
            let result = super::write_tag(&tag, 10, Vec::new());
            assert!(matches!(result, Err(Error::InvalidData(_))));
        }
    }

    fn font_with_glyphs(flags: FontFlag, num_glyphs: u16) -> Font2<'static> {
        let has_layout = flags.contains(FontFlag::HAS_LAYOUT);
        Font2 {
            version: 3,
            id: 1,
            name: SwfStr::from_bytes(b"Font"),
            language: Language::Unknown,
            layout: has_layout.then(|| FontLayout {
                ascent: 100,
                descent: 20,
                leading: 5,
                kerning: vec![KerningRecord {
                    left_code: 0,
                    right_code: 1,
                    adjustment: Twips::new(7),
                }],
            }),
            glyphs: (0..num_glyphs)
                .map(|code| Glyph {
                    shape_records: vec![],
                    code,
                    advance: if has_layout { 30 } else { 0 },
                    bounds: has_layout.then(Rectangle::default),
                })
                .collect(),
            flags,
        }
    }

    /// Writes a font, and checks what reading it back gives.
    fn assert_font_reads_back(font: &Font2, expected: &Font2) {
        use crate::read::Reader;

        let mut buf = Vec::new();
        let mut writer = Writer::new(&mut buf, 10);
        writer.write_define_font_2(font).unwrap();

        let mut reader = Reader::new(&buf, 10);
        let reread = reader.read_tag().unwrap();
        assert_eq!(reread, Tag::DefineFont2(Box::new(expected.clone())));
    }

    fn assert_font_is_invalid(font: &Font2) {
        let mut writer = Writer::new(Vec::new(), 10);
        let result = writer.write_define_font_2(font);
        assert!(matches!(result, Err(Error::InvalidData(_))));
    }

    #[test]
    fn write_define_font_2_name_too_long() {
        let mut font = font_with_glyphs(FontFlag::HAS_LAYOUT, 2);

        font.name = SwfStr::from_bytes(&[b'A'; 255]);
        assert_font_reads_back(&font, &font);

        font.name = SwfStr::from_bytes(&[b'A'; 256]);
        assert_font_is_invalid(&font);
    }

    #[test]
    fn write_define_font_2_wide_offsets_flag() {
        // The font asks for wide offsets, even though narrow ones would fit.
        let font = font_with_glyphs(
            FontFlag::HAS_WIDE_CODES | FontFlag::HAS_WIDE_OFFSETS | FontFlag::HAS_LAYOUT,
            2,
        );
        assert_font_reads_back(&font, &font);
    }

    #[test]
    fn write_define_font_2_narrow_codes() {
        // Neither wide codes nor ANSI.
        let font = font_with_glyphs(FontFlag::HAS_LAYOUT, 2);
        assert_font_reads_back(&font, &font);
    }

    #[test]
    fn write_define_font_2_code_out_of_range() {
        // Codes of the glyphs are consecutive and start from 0.
        let font = font_with_glyphs(FontFlag::empty(), 256);
        assert_font_reads_back(&font, &font);

        let font = font_with_glyphs(FontFlag::empty(), 257);
        assert_font_is_invalid(&font);

        let font = font_with_glyphs(FontFlag::HAS_WIDE_CODES, 257);
        assert_font_reads_back(&font, &font);
    }

    #[test]
    fn write_define_font_2_kerning_code_out_of_range() {
        let font = |flags, left_code, right_code| {
            let mut font = font_with_glyphs(FontFlag::HAS_LAYOUT | flags, 2);
            font.layout.as_mut().unwrap().kerning = vec![KerningRecord {
                left_code,
                right_code,
                adjustment: Twips::new(7),
            }];
            font
        };

        let narrow = font(FontFlag::empty(), 255, 255);
        assert_font_reads_back(&narrow, &narrow);

        assert_font_is_invalid(&font(FontFlag::empty(), 256, 255));
        assert_font_is_invalid(&font(FontFlag::empty(), 255, 256));

        let wide = font(FontFlag::HAS_WIDE_CODES, 256, 256);
        assert_font_reads_back(&wide, &wide);
    }

    #[test]
    fn write_define_font_2_large_offset_table() {
        // The glyph shapes alone fit in 16 bits,
        // but their offsets from the start of the OffsetTable do not.
        let font = font_with_glyphs(FontFlag::HAS_WIDE_CODES, 20000);
        let mut expected = font.clone();
        expected.flags |= FontFlag::HAS_WIDE_OFFSETS;
        assert_font_reads_back(&font, &expected);
    }

    #[test]
    fn write_define_font_align_zones_masks() {
        use crate::read::Reader;

        let zone = |has_x, has_y| FontAlignZone {
            left: 1,
            width: 2,
            bottom: 3,
            height: 4,
            has_x,
            has_y,
        };
        let tag = Tag::DefineFontAlignZones {
            id: 1,
            thickness: FontThickness::Thin,
            zones: vec![
                zone(false, false),
                zone(true, false),
                zone(false, true),
                zone(true, true),
            ],
        };

        let mut buf = Vec::new();
        super::write_tag(&tag, 10, &mut buf).unwrap();
        // After the tag header, the ID and the thickness, each zone ends with its mask.
        let masks: Vec<u8> = buf[5..].chunks(10).map(|zone| zone[9]).collect();
        assert_eq!(masks, [0b00, 0b01, 0b10, 0b11]);

        let mut reader = Reader::new(&buf, 10);
        assert_eq!(reader.read_tag().unwrap(), tag);
    }

    #[test]
    fn write_define_font_2_no_glyphs_with_layout() {
        let font = font_with_glyphs(FontFlag::HAS_WIDE_CODES | FontFlag::HAS_LAYOUT, 0);
        assert_font_reads_back(&font, &font);

        let font = font_with_glyphs(
            FontFlag::HAS_WIDE_CODES | FontFlag::HAS_WIDE_OFFSETS | FontFlag::HAS_LAYOUT,
            0,
        );
        assert_font_reads_back(&font, &font);
    }

    #[test]
    fn write_define_bits_jpeg_4() {
        use crate::read::Reader;

        let tag = Tag::DefineBitsJpeg3(DefineBitsJpeg3 {
            id: 1,
            version: 4,
            deblocking: Fixed8::from_f32(0.5),
            data: b"abc",
            alpha_data: b"xy",
        });

        let mut buf = Vec::new();
        super::write_tag(&tag, 10, &mut buf).unwrap();
        assert_eq!(
            buf,
            [
                0b10_001101,
                0b00010110, // DefineBitsJPEG4, 13 bytes
                1,
                0, // ID
                3,
                0,
                0,
                0, // Offset of the alpha data
                0x80,
                0, // Deblocking
                b'a',
                b'b',
                b'c', // Image data
                b'x',
                b'y', // Alpha data
            ]
        );

        let mut reader = Reader::new(&buf, 10);
        assert_eq!(reader.read_tag().unwrap(), tag);
    }

    #[test]
    fn write_define_font_info() {
        use crate::read::Reader;

        let font_info = FontInfo {
            id: 1,
            version: 1,
            name: SwfStr::from_bytes(b"Schauer"),
            flags: FontInfoFlag::HAS_WIDE_CODES | FontInfoFlag::IS_BOLD,
            language: Language::Unknown,
            code_table: vec![
                80, 108, 97, 121, 32, 109, 111, 118, 105, 101, 53, 48, 54, 75, 103, 115, 116, 74,
                65, 67, 83, 86, 71, 84, 89, 76, 69, 42, 104, 46, 73, 100, 87, 107, 110, 102, 117,
                99, 114, 63, 79, 39, 119, 44, 112, 33, 120, 72, 122, 58, 77, 45, 98, 40, 41, 70,
            ],
        };

        let mut buf = Vec::new();
        let mut writer = Writer::new(&mut buf, 4);
        writer.write_define_font_info(&font_info).unwrap();

        let mut reader = Reader::new(&buf, 4);
        let reread = reader.read_tag().unwrap();

        assert_eq!(reread, Tag::DefineFontInfo(Box::new(font_info)));
    }

    #[test]
    fn write_define_font_info_name_too_long() {
        let write = |name: &[u8]| {
            let font_info = FontInfo {
                id: 1,
                version: 1,
                name: SwfStr::from_bytes(name),
                flags: FontInfoFlag::empty(),
                language: Language::Unknown,
                code_table: vec![],
            };
            Writer::new(Vec::new(), 6).write_define_font_info(&font_info)
        };

        write(&[b'A'; 255]).unwrap();
        assert!(matches!(write(&[b'A'; 256]), Err(Error::InvalidData(_))));
    }

    #[test]
    fn write_define_font_info_code_out_of_range() {
        for version in 1..=2 {
            let mut font_info = FontInfo {
                id: 1,
                version,
                name: SwfStr::from_bytes(b"A"),
                flags: FontInfoFlag::empty(),
                language: Language::Unknown,
                code_table: vec![255],
            };
            let write =
                |font_info: &FontInfo| Writer::new(Vec::new(), 6).write_define_font_info(font_info);

            write(&font_info).unwrap();

            font_info.code_table = vec![256];
            assert!(matches!(write(&font_info), Err(Error::InvalidData(_))));

            font_info.flags = FontInfoFlag::HAS_WIDE_CODES;
            write(&font_info).unwrap();
        }
    }
}
