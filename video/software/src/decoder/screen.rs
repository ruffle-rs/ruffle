// This module is heavily based on flashsv.rs from NihAV,
// written by Kostya Shishkov, with permission.

use crate::decoder::VideoDecoder;
use ruffle_render::bitmap::BitmapFormat;
use ruffle_video::error::Error;

use flate2::Decompress;
use ruffle_video::frame::{DecodedFrame, EncodedFrame, FrameDependency};

#[derive(thiserror::Error, Debug)]
pub enum ScreenError {
    #[error("Unexpected end of file")]
    UnexpectedEOF,

    #[error("Decompression error")]
    DecompressionError(#[from] flate2::DecompressError),

    #[error("Invalid frame type: {0}")]
    InvalidFrameType(u8),

    #[error("Missing reference frame")]
    MissingReferenceFrame,

    #[error("Not all blocks were updated by a supposed keyframe")]
    KeyframeInvalid,
}

impl From<ScreenError> for Error {
    fn from(error: ScreenError) -> Self {
        Error::DecoderError(Box::new(error))
    }
}

/// Screen Video (V1 only) decoder.
pub struct ScreenVideoDecoder {
    w: usize,
    h: usize,
    block_w: usize,
    block_h: usize,

    scratch: Vec<u8>,

    last_frame: Vec<u8>,
}

struct ByteReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteReader<'a> {
    const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    const fn read_byte(&mut self) -> Result<u8, ScreenError> {
        if self.pos >= self.data.len() {
            return Err(ScreenError::UnexpectedEOF);
        }
        let byte = self.data[self.pos];
        self.pos += 1;
        Ok(byte)
    }

    fn read_u16be(&mut self) -> Result<u16, ScreenError> {
        let byte1 = self.read_byte()?;
        let byte2 = self.read_byte()?;
        Ok(((byte1 as u16) << 8) | (byte2 as u16))
    }

    fn read_buf_ref(&mut self, length: usize) -> Result<&[u8], ScreenError> {
        if self.pos + length > self.data.len() {
            return Err(ScreenError::UnexpectedEOF);
        }
        let result = &self.data[self.pos..self.pos + length];
        self.pos += length;
        Ok(result)
    }
}

impl ScreenVideoDecoder {
    pub const fn new() -> Self {
        Self {
            w: 0,
            h: 0,
            block_w: 0,
            block_h: 0,
            scratch: vec![],
            last_frame: vec![],
        }
    }

    fn decode_v1(&mut self, src: &mut ByteReader) -> Result<bool, Error> {
        let stride = self.w * 3;
        let data = self.last_frame.as_mut_slice();

        let mut is_intra = true;
        for (yy, row) in data.chunks_mut(stride * self.block_h).enumerate() {
            let cur_h = (self.h - yy * self.block_h).min(self.block_h);
            for x in (0..self.w).step_by(self.block_w) {
                let cur_w = (self.w - x).min(self.block_w);

                let data_size = src.read_u16be()? as usize;
                if data_size > 0 {
                    let tile = &mut self.scratch[..cur_w * cur_h * 3];
                    Decompress::new(true)
                        .decompress(
                            src.read_buf_ref(data_size)?,
                            tile,
                            flate2::FlushDecompress::Finish,
                        )
                        .map_err(ScreenError::DecompressionError)?;

                    for (dst, src) in row[x * 3..].chunks_mut(stride).zip(tile.chunks(cur_w * 3)) {
                        dst[..cur_w * 3].copy_from_slice(src);
                    }
                } else {
                    is_intra = false;
                }
            }
        }
        Ok(is_intra)
    }
}

impl VideoDecoder for ScreenVideoDecoder {
    fn preload_frame(&mut self, encoded_frame: EncodedFrame<'_>) -> Result<FrameDependency, Error> {
        // There's this extra, undocumented byte between the VideoFrame tag headers and the actual
        // SCREENVIDEOPACKET contents, which is the FrameType + CodecID fields of the VIDEODATA tags
        // in FLV. This is super helpful, because it encodes whether the frame is a keyframe or not.

        // Just a quick sanity check for codec IDs...
        debug_assert!(encoded_frame.data[0] & 0xF == 3);

        match encoded_frame.data[0] >> 4 {
            1 => Ok(FrameDependency::None),
            2 => Ok(FrameDependency::Past),
            x => Err(ScreenError::InvalidFrameType(x).into()),
        }
    }

    fn decode_frame_dyn(
        &mut self,
        encoded_frame: EncodedFrame<'_>,
        callback: &mut dyn FnMut(DecodedFrame<'_>),
    ) -> Result<(), Error> {
        let is_keyframe = encoded_frame.data[0] >> 4 == 1;

        if !is_keyframe && self.last_frame.is_empty() {
            return Err(ScreenError::MissingReferenceFrame.into());
        }

        // Need to drop the extra preceding byte
        let mut br = ByteReader::new(&encoded_frame.data[1..]);

        let hdr0 = br.read_u16be()? as usize;
        let blk_w = (hdr0 >> 12) * 16 + 16;
        let w = hdr0 & 0xFFF;

        let hdr1 = br.read_u16be()? as usize;
        let blk_h = (hdr1 >> 12) * 16 + 16;
        let h = hdr1 & 0xFFF;

        debug_assert!(w != 0 && h != 0 && blk_w != 0 && blk_h != 0);

        let block_size = blk_w * blk_h * 3;
        let frame_size = w * h * 3;

        if self.w != w || self.h != h || self.block_w != blk_w || self.block_h != blk_h {
            self.w = w;
            self.h = h;
            self.block_w = blk_w;
            self.block_h = blk_h;
            // The scratch buffer is used for temporary tile data and the final RGB frame.
            self.scratch
                .resize(std::cmp::max(block_size, frame_size), 0);
            // Flush previous frame.
            self.last_frame.clear();
            self.last_frame.resize(frame_size, 0);
        }

        let is_intra = self.decode_v1(&mut br)?;

        if is_intra != is_keyframe {
            return Err(ScreenError::KeyframeInvalid.into());
        }

        // `last_frame` was updated in-place by `decode_v1`.
        let data = &self.last_frame[..frame_size];

        // convert from BGR to RGB and flip Y
        let rgb = &mut self.scratch[..frame_size];
        for y in 0..h {
            let data_row = &data[y * w * 3..(y + 1) * w * 3];
            let rgb_row = &mut rgb[(h - y - 1) * w * 3..(h - y) * w * 3];

            for (bgr, rgb) in data_row.chunks(3).zip(rgb_row.chunks_mut(3)) {
                rgb.copy_from_slice(&[bgr[2], bgr[1], bgr[0]]);
            }
        }

        callback(DecodedFrame::new(
            w as u32,
            h as u32,
            BitmapFormat::Rgb,
            &*rgb,
        ));
        Ok(())
    }
}

impl Default for ScreenVideoDecoder {
    fn default() -> Self {
        Self::new()
    }
}
