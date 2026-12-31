pub mod atlas;

use h263_rs_yuv::bt601::yuv420_to_rgba;
use half::f16;
use ruffle_wstr::{FromWStr, WStr};
use std::any::Any;
use std::borrow::Cow;
use std::fmt::Debug;
use std::num::{NonZero, NonZeroUsize};
use std::sync::Arc;

use swf::{Rectangle, Twips};
use texpresso::{Algorithm, COLOUR_WEIGHTS_UNIFORM, Format, Params};

use crate::backend::RenderBackend;
use crate::matrix::Matrix;

#[derive(Clone, Debug)]
pub struct BitmapHandle(pub Arc<dyn BitmapHandleImpl>);

impl PartialEq for BitmapHandle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

pub trait BitmapHandleImpl: Any + Debug {}

/// Info returned by the `register_bitmap` methods.
#[derive(Clone, Debug)]
pub struct BitmapInfo {
    pub handle: BitmapHandle,
    pub width: u32,
    pub height: u32,
}

impl BitmapInfo {
    pub fn full_region(&self) -> PixelRegion {
        PixelRegion::for_whole_size(self.width, self.height)
    }
}

#[derive(Copy, Clone, Debug)]
pub struct BitmapSize {
    pub width: u32,
    pub height: u32,
}

/// An object that returns a bitmap given an ID.
///
/// This is used by render backends to get the bitmap used in a bitmap fill.
/// For movie libraries, this will return the bitmap with the given character ID.
pub trait BitmapSource {
    fn bitmap_size(&self, id: u16) -> Option<BitmapSize>;
    fn bitmap_handle(&self, id: u16, renderer: &mut dyn RenderBackend) -> Option<BitmapHandle>;
}

pub type RgbaBufRead<'a> = Box<dyn FnOnce(&[u8], u32) + 'a>;

pub trait SyncHandle: Any + Debug {}

impl Clone for Box<dyn SyncHandle> {
    fn clone(&self) -> Box<dyn SyncHandle> {
        panic!("SyncHandle should have been consumed before clone() is called!")
    }
}

/// How bitmaps should snap to the pixel grid when rendering
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PixelSnapping {
    /// Always snap the bitmap to the pixel grid
    Always,

    /// Only snap the bitmap to the pixel grid if it has no rotation/skew, and is 99.9% to 100.1% scale
    Auto,

    /// Never snap the bitmap to the pixel grid
    Never,
}

impl FromWStr for PixelSnapping {
    type Err = ();

    fn from_wstr(s: &WStr) -> Result<Self, Self::Err> {
        if s == b"always" {
            Ok(PixelSnapping::Always)
        } else if s == b"auto" {
            Ok(PixelSnapping::Auto)
        } else if s == b"never" {
            Ok(PixelSnapping::Never)
        } else {
            Err(())
        }
    }
}

impl PixelSnapping {
    pub fn apply(&self, matrix: &mut Matrix) {
        match self {
            PixelSnapping::Always => {
                matrix.tx = Twips::from_pixels(matrix.tx.to_pixels().round());
                matrix.ty = Twips::from_pixels(matrix.ty.to_pixels().round());
            }
            PixelSnapping::Auto => {
                if (matrix.a >= 0.999 && matrix.a <= 1.001)
                    && (matrix.d >= 0.999 && matrix.d <= 1.001)
                    && matrix.b == 0.0
                    && matrix.c == 0.0
                {
                    matrix.a = 1.0;
                    matrix.d = 1.0;
                    matrix.tx = Twips::from_pixels(matrix.tx.to_pixels().round());
                    matrix.ty = Twips::from_pixels(matrix.ty.to_pixels().round());
                }
            }
            PixelSnapping::Never => {}
        }
    }
}

/// Decoded bitmap data from an SWF tag.
#[derive(Clone, Debug)]
pub struct Bitmap<'a> {
    width: u32,
    height: u32,
    format: BitmapFormat,
    data: Cow<'a, [u8]>,
}

impl<'a> Bitmap<'a> {
    // Produces an zero-sized image with the given format.
    #[inline]
    pub fn empty(format: BitmapFormat) -> Self {
        Self {
            width: 0,
            height: 0,
            format,
            data: Cow::Borrowed(&[]),
        }
    }

    /// Ensures that `data` is the correct size for the given `width` and `height`.
    #[inline]
    pub fn new<D>(width: u32, height: u32, format: BitmapFormat, data: D) -> Self
    where
        D: Into<Cow<'a, [u8]>>,
    {
        let mut data = data.into();

        // If the size is incorrect, either we screwed up or the decoder screwed up.
        let expected_len = format.length_for_size(width as usize, height as usize);
        if data.len() != expected_len {
            Self::resize_data(&mut data, expected_len);
        }

        Self {
            width,
            height,
            format,
            data,
        }
    }

    #[inline(never)]
    #[cold]
    fn resize_data(data: &mut Cow<'_, [u8]>, expected_len: usize) {
        let len = data.len();
        assert_ne!(len, expected_len);
        tracing::warn!("Incorrect bitmap data size, expected {expected_len} bytes, got {len}");

        match (&mut *data, expected_len.checked_sub(len)) {
            // Not enough data: ensure we have an owned buffer with enough space to hold
            // the extra padding.
            (Cow::Borrowed(slice), Some(_)) => {
                // Allocate the owned buffer ourselves instead of using `Cow::to_mut`, to avoid
                // a reallocation if the buffer needs to be padded.
                let mut vec = Vec::with_capacity(expected_len);
                vec.extend_from_slice(slice);
                *data = Cow::Owned(vec);
            }
            (Cow::Owned(buf), Some(extra)) => buf.reserve_exact(extra),

            // Too much data: truncate the excess.
            (Cow::Borrowed(slice), None) => *slice = &slice[..expected_len],
            // The `resize` call just after this will take care of the truncation.
            (Cow::Owned(_), None) => (),
        }

        // Thanks to the previous `match`, this will never have to reallocate.
        if let Cow::Owned(buf) = data {
            buf.resize(expected_len, 0);
        }
    }

    #[inline]
    pub fn reborrow(&self) -> Bitmap<'_> {
        Bitmap {
            width: self.width,
            height: self.height,
            format: self.format,
            data: Cow::Borrowed(&self.data),
        }
    }

    #[inline]
    pub fn into_buf(self) -> Cow<'a, [u8]> {
        self.data
    }

    pub fn to_rgb(mut self) -> Self {
        // Converts this bitmap to RGB, if it is not already.
        match self.format {
            BitmapFormat::Rgb => {} // no-op
            BitmapFormat::Rgba => unreachable!("Can't convert RGBA Bitmap to RGB"),
            BitmapFormat::Yuv420p => {
                let luma_len = (self.width * self.height) as usize;
                let chroma_len = (self.chroma_width() * self.chroma_height()) as usize;

                let y = &self.data[0..luma_len];
                let u = &self.data[luma_len..luma_len + chroma_len];
                let v = &self.data[luma_len + chroma_len..luma_len + 2 * chroma_len];

                self.data = yuv420_to_rgba(y, u, v, self.width as usize)
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .flat_map(|rgba| [rgba[0], rgba[1], rgba[2]])
                    .collect();
            }
            BitmapFormat::Yuva420p => unreachable!("Can't convert YUVA Bitmap to RGB"),
            BitmapFormat::Rgba16Float => unreachable!("Can't convert Rgba16Float Bitmap to RGB"),
            BitmapFormat::Bc3RgbaUnorm => unreachable!("Can't convert Bc3RgbaUnorm Bitmap to RGB"),
        }

        self.format = BitmapFormat::Rgb;

        self
    }

    pub fn to_rgba(mut self) -> Self {
        // Converts this bitmap to RGBA, if it is not already.
        match self.format {
            BitmapFormat::Rgb => {
                self.data = self
                    .data
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255])
                    .collect();
            }
            BitmapFormat::Rgba => {} // no-op
            BitmapFormat::Yuv420p => {
                let luma_len = (self.width * self.height) as usize;
                let chroma_len = (self.chroma_width() * self.chroma_height()) as usize;

                let y = &self.data[0..luma_len];
                let u = &self.data[luma_len..luma_len + chroma_len];
                let v = &self.data[luma_len + chroma_len..luma_len + 2 * chroma_len];

                self.data = Cow::Owned(yuv420_to_rgba(y, u, v, self.width as usize));
            }
            BitmapFormat::Yuva420p => {
                let luma_len = (self.width * self.height) as usize;
                let chroma_len = (self.chroma_width() * self.chroma_height()) as usize;

                let y = &self.data[0..luma_len];
                let u = &self.data[luma_len..luma_len + chroma_len];
                let v = &self.data[luma_len + chroma_len..luma_len + chroma_len + chroma_len];
                let a = &self.data[luma_len + 2 * chroma_len..2 * luma_len + 2 * chroma_len];

                let rgba = yuv420_to_rgba(y, u, v, self.width as usize);

                // RGB components need to be clamped to alpha to avoid invalid premultiplied colors
                self.data = rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(a)
                    .flat_map(|(rgba, a)| [rgba[0].min(*a), rgba[1].min(*a), rgba[2].min(*a), *a])
                    .collect()
            }
            BitmapFormat::Rgba16Float => {
                unreachable!("Can't convert Rgba16Float Bitmap to RGBA")
            }
            BitmapFormat::Bc3RgbaUnorm => {
                unreachable!("Can't convert Bc3RgbaUnorm Bitmap to RGBA")
            }
        }

        self.format = BitmapFormat::Rgba;

        self
    }

    /// Converts this bitmap to RGBA16 float format.
    /// This method expects the bitmap to already be in RGBA format.
    pub fn to_rgba16_float(mut self) -> Self {
        match self.format {
            BitmapFormat::Rgba => {
                self.data = self
                    .data
                    .iter()
                    .flat_map(|&byte| f16::from_f32(byte as f32 / 255.0).to_le_bytes())
                    .collect();
            }
            BitmapFormat::Rgba16Float => {} // no-op
            _ => panic!(
                "Can't convert {:?} Bitmap to Rgba16Float, convert to RGBA first",
                self.format
            ),
        }

        self.format = BitmapFormat::Rgba16Float;

        self
    }

    /// Converts this bitmap to BC3/DXT5 compressed format.
    /// This method expects the bitmap to already be in RGBA format.
    pub fn to_bc3_rgba_unorm(mut self) -> Self {
        match self.format {
            BitmapFormat::Rgba => {
                let format = Format::Bc3;
                let width = self.width as usize;
                let height = self.height as usize;

                let compressed_size = format.compressed_size(width, height);
                let mut buffer = vec![0u8; compressed_size];

                let params = Params {
                    algorithm: Algorithm::RangeFit,
                    weights: COLOUR_WEIGHTS_UNIFORM,
                    ..Params::default()
                };
                format.compress(&self.data, width, height, params, &mut buffer);

                self.data = Cow::Owned(buffer);
            }
            BitmapFormat::Bc3RgbaUnorm => {} // no-op
            _ => panic!(
                "Can't convert {:?} Bitmap to Bc3RgbaUnorm, convert to RGBA first",
                self.format
            ),
        }

        self.format = BitmapFormat::Bc3RgbaUnorm;

        self
    }

    #[inline]
    pub fn width(&self) -> u32 {
        self.width
    }

    #[inline]
    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn chroma_width(&self) -> u32 {
        match self.format {
            BitmapFormat::Yuv420p | BitmapFormat::Yuva420p => self.width.div_ceil(2),
            _ => unreachable!("Can't get chroma width for non-YUV bitmap"),
        }
    }

    pub fn chroma_height(&self) -> u32 {
        match self.format {
            BitmapFormat::Yuv420p | BitmapFormat::Yuva420p => self.height.div_ceil(2),
            _ => unreachable!("Can't get chroma height for non-YUV bitmap"),
        }
    }

    #[inline]
    pub fn format(&self) -> BitmapFormat {
        self.format
    }

    #[inline]
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Copies the pixel data from `source` into this bitmap, placing its
    /// top-left corner at `(x, y)`. Both bitmaps must share the same format.
    pub fn set_region(&mut self, source: &Bitmap<'_>, x: u32, y: u32) {
        assert_eq!(
            self.format, source.format,
            "Can't copy a region between bitmaps of different formats"
        );
        let bytes_per_pixel = self
            .format
            .bytes_per_pixel()
            .expect("Unsupported bitmap for region operations")
            .get();
        assert!(x + source.width <= self.width);
        assert!(y + source.height <= self.height);

        let dest_stride = self.width as usize * bytes_per_pixel;
        let src_stride = source.width as usize * bytes_per_pixel;
        let dest_data = self.data.to_mut();

        for row in 0..source.height as usize {
            let dest_offset = (y as usize + row) * dest_stride + x as usize * bytes_per_pixel;
            let src_offset = row * src_stride;
            dest_data[dest_offset..dest_offset + src_stride]
                .copy_from_slice(&source.data[src_offset..src_offset + src_stride]);
        }
    }

    /// Zeroes out the pixel data within the given region.
    pub fn clear_region(&mut self, x: u32, y: u32, width: u32, height: u32) {
        let bytes_per_pixel = self
            .format
            .bytes_per_pixel()
            .expect("Unsupported bitmap for region operations")
            .get();
        assert!(x + width <= self.width);
        assert!(y + height <= self.height);

        let dest_stride = self.width as usize * bytes_per_pixel;
        let row_len = width as usize * bytes_per_pixel;
        let dest_data = self.data.to_mut();

        for row in 0..height as usize {
            let dest_offset = (y as usize + row) * dest_stride + x as usize * bytes_per_pixel;
            dest_data[dest_offset..dest_offset + row_len].fill(0);
        }
    }

    pub fn as_colors(&self) -> impl Iterator<Item = u32> + '_ {
        let chunks = match self.format {
            BitmapFormat::Rgb => self.data.chunks_exact(3),
            BitmapFormat::Rgba => self.data.chunks_exact(4),
            _ => unimplemented!(
                "Can't iterate over non-RGB(A) bitmaps as colors, convert with `to_rgba` first"
            ),
        };
        chunks.map(|chunk| {
            let red = chunk[0];
            let green = chunk[1];
            let blue = chunk[2];
            let alpha = chunk.get(3).copied().unwrap_or(0xFF);
            u32::from_le_bytes([blue, green, red, alpha])
        })
    }
}

/// The pixel format of the bitmap data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BitmapFormat {
    /// 24-bit RGB.
    Rgb,

    /// 32-bit RGBA with premultiplied alpha.
    Rgba,

    /// planar YUV 420
    Yuv420p,

    /// planar YUV 420, premultiplied with alpha (RGB channels are to be clamped after conversion)
    Yuva420p,

    /// 16-bit float per channel RGBA.
    Rgba16Float,

    /// BC3/DXT5 compressed RGBA.
    Bc3RgbaUnorm,
}

impl BitmapFormat {
    #[inline]
    pub fn length_for_size(self, width: usize, height: usize) -> usize {
        match self {
            BitmapFormat::Rgb => width * height * 3,
            BitmapFormat::Rgba => width * height * 4,
            BitmapFormat::Yuv420p => width * height + width.div_ceil(2) * height.div_ceil(2) * 2,
            BitmapFormat::Yuva420p => {
                width * height * 2 + width.div_ceil(2) * height.div_ceil(2) * 2
            }
            BitmapFormat::Rgba16Float => width * height * 8,
            BitmapFormat::Bc3RgbaUnorm => width.div_ceil(4) * height.div_ceil(4) * 16,
        }
    }

    pub fn supports_transparency(self) -> bool {
        match self {
            BitmapFormat::Rgb => false,
            BitmapFormat::Rgba => true,
            BitmapFormat::Yuv420p => false,
            BitmapFormat::Yuva420p => true,
            BitmapFormat::Rgba16Float => true,
            BitmapFormat::Bc3RgbaUnorm => true,
        }
    }

    pub fn bytes_per_pixel(self) -> Option<NonZeroUsize> {
        match self {
            #[allow(clippy::unwrap_used)]
            BitmapFormat::Rgb => Some(NonZero::new(3).unwrap()),
            #[allow(clippy::unwrap_used)]
            BitmapFormat::Rgba => Some(NonZero::new(4).unwrap()),
            #[allow(clippy::unwrap_used)]
            BitmapFormat::Rgba16Float => Some(NonZero::new(8).unwrap()),
            BitmapFormat::Yuv420p => None,
            BitmapFormat::Yuva420p => None,
            // Block-compressed, so there is no per-pixel size.
            BitmapFormat::Bc3RgbaUnorm => None,
        }
    }
}

#[inline]
fn intersection_same_coordinate_system(
    (r1_x_min, r1_y_min, r1_x_max, r1_y_max): (i64, i64, i64, i64),
    (r2_x_min, r2_y_min, r2_x_max, r2_y_max): (i64, i64, i64, i64),
) -> (i64, i64, i64, i64) {
    // To guard against 'min' being larger than 'max'.
    let r1_x_min = r1_x_min.min(r1_x_max);
    let r1_y_min = r1_y_min.min(r1_y_max);
    let r2_x_min = r2_x_min.min(r2_x_max);
    let r2_y_min = r2_y_min.min(r2_y_max);

    // First part of intersection.
    let r3_x_min = r1_x_min.max(r2_x_min);
    let r3_y_min = r1_y_min.max(r2_y_min);
    let r3_x_max = r1_x_max.min(r2_x_max);
    let r3_y_max = r1_y_max.min(r2_y_max);

    // In case of no overlap.
    let r3_x_min = r3_x_min.min(r3_x_max);
    let r3_y_min = r3_y_min.min(r3_y_max);

    (r3_x_min, r3_y_min, r3_x_max, r3_y_max)
}

#[inline]
fn translate_region(
    (r_x_min, r_y_min, r_x_max, r_y_max): (i64, i64, i64, i64),
    (trans_x, trans_y): (i64, i64),
) -> (i64, i64, i64, i64) {
    (
        r_x_min + trans_x,
        r_y_min + trans_y,
        r_x_max + trans_x,
        r_y_max + trans_y,
    )
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct PixelRegion {
    pub x_min: u32,
    pub y_min: u32,
    pub x_max: u32,
    pub y_max: u32,
}

impl PixelRegion {
    pub fn encompassing_twips(a: (Twips, Twips), b: (Twips, Twips)) -> Self {
        // Figure out what our two ranges are
        let (min, max) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));

        // Increase max by one pixel as we've calculated the *encompassed* max
        let max = (max.0 + Twips::ONE_PX, max.1 + Twips::ONE_PX);

        // Make sure we're never going below 0
        Self {
            x_min: min.0.to_pixels().floor().max(0.0) as u32,
            y_min: min.1.to_pixels().floor().max(0.0) as u32,
            x_max: max.0.to_pixels().ceil().max(0.0) as u32,
            y_max: max.1.to_pixels().ceil().max(0.0) as u32,
        }
    }

    pub fn for_region_i32(x: i32, y: i32, width: i32, height: i32) -> Self {
        let a = (x, y);
        let b = (x.saturating_add(width), y.saturating_add(height));
        let (min, max) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));

        Self {
            x_min: min.0.max(0) as u32,
            y_min: min.1.max(0) as u32,
            x_max: max.0.max(0) as u32,
            y_max: max.1.max(0) as u32,
        }
    }

    pub fn for_region(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x_min: x,
            y_min: y,
            x_max: x.saturating_add(width),
            y_max: y.saturating_add(height),
        }
    }

    pub fn encompassing_pixels_i32(a: (i32, i32), b: (i32, i32)) -> Self {
        Self::encompassing_pixels(
            (a.0.max(0) as u32, a.1.max(0) as u32),
            (b.0.max(0) as u32, b.1.max(0) as u32),
        )
    }

    pub fn encompassing_pixels(a: (u32, u32), b: (u32, u32)) -> Self {
        // Figure out what our two ranges are
        let (min, max) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));

        // Increase max by one pixel as we've calculated the *encompassed* max
        let max = (max.0.saturating_add(1), max.1.saturating_add(1));

        Self {
            x_min: min.0,
            y_min: min.1,
            x_max: max.0,
            y_max: max.1,
        }
    }

    pub fn for_whole_size(width: u32, height: u32) -> Self {
        Self {
            x_min: 0,
            y_min: 0,
            x_max: width,
            y_max: height,
        }
    }

    pub fn for_pixel(x: u32, y: u32) -> Self {
        Self {
            x_min: x,
            y_min: y,
            x_max: x + 1,
            y_max: y + 1,
        }
    }

    pub fn clamp(&mut self, width: u32, height: u32) {
        self.x_min = self.x_min.min(width);
        self.y_min = self.y_min.min(height);
        self.x_max = self.x_max.min(width);
        self.y_max = self.y_max.min(height);
    }

    pub fn union(&mut self, other: PixelRegion) {
        self.x_min = self.x_min.min(other.x_min);
        self.y_min = self.y_min.min(other.y_min);
        self.x_max = self.x_max.max(other.x_max);
        self.y_max = self.y_max.max(other.y_max);
    }

    pub fn encompass(&mut self, x: u32, y: u32) {
        self.x_min = self.x_min.min(x);
        self.y_min = self.y_min.min(y);
        self.x_max = self.x_max.max(x + 1);
        self.y_max = self.y_max.max(y + 1);
    }

    pub fn intersects(&self, other: PixelRegion) -> bool {
        // An empty region contains no pixels, and so never intersects anything,
        // even another region it's positioned inside of.
        if self.is_empty() || other.is_empty() {
            return false;
        }

        self.x_min < other.x_max
            && self.x_max > other.x_min
            && self.y_min < other.y_max
            && self.y_max > other.y_min
    }

    pub fn is_empty(&self) -> bool {
        self.x_min >= self.x_max || self.y_min >= self.y_max
    }

    pub fn width(&self) -> u32 {
        self.x_max - self.x_min
    }

    pub fn height(&self) -> u32 {
        self.y_max - self.y_min
    }

    /// Clamps this PixelRegion to a theoretical overlap of another PixelRegion,
    /// referring to "overlapping pixels" (such as a copy destination vs copy source),
    /// in such a way that only pixels that are valid for both PixelRegions are valid.
    ///
    /// The other PixelRegion is also clamped to reflect the same overlap.
    ///
    /// The overlap of two regions starts at `self_point` on `self`, and `other_point` on `other`,
    /// and is at most `size` big.
    ///
    /// The overlap does not actually need to happen on the same coordinate plane,
    /// for example -1,-1 on this may be 100,100 on other, with an overlap region of 5x5.
    /// As long as both textures can fit that, that's considered an overlap.
    /// However, since -1,-1 is outside of the valid area on the first region,
    /// the overlap actually happens at 0,0 and 101,101 for a size of 4x4.
    pub fn clamp_with_intersection(
        &mut self,
        self_point: (i32, i32),
        other_point: (i32, i32),
        size: (i32, i32),
        other: &mut PixelRegion,
    ) {
        // Use i64, so that the points and the size can be any i32 without
        // overflowing.
        let self_point = (self_point.0 as i64, self_point.1 as i64);
        let other_point = (other_point.0 as i64, other_point.1 as i64);
        let size = (size.0 as i64, size.1 as i64);

        // Translate both regions to same coordinate system.

        let r1 = (
            self.x_min as i64,
            self.y_min as i64,
            self.x_max as i64,
            self.y_max as i64,
        );
        let r2 = (
            other.x_min as i64,
            other.y_min as i64,
            other.x_max as i64,
            other.y_max as i64,
        );

        let r1_trans = translate_region(r1, (-self_point.0, -self_point.1));
        let r2_trans = translate_region(r2, (-other_point.0, -other_point.1));

        // Intersection.

        let inters = intersection_same_coordinate_system(
            intersection_same_coordinate_system(r1_trans, r2_trans),
            (0, 0, size.0, size.1),
        );

        // Translate the intersection back.

        let r1_result = translate_region(inters, self_point);
        let r2_result = translate_region(inters, other_point);

        // Ensure empty results yield (0, 0, 0, 0).

        let is_empty = inters.0 == inters.2 || inters.1 == inters.3;

        let r1_result = if is_empty { (0, 0, 0, 0) } else { r1_result };
        let r2_result = if is_empty { (0, 0, 0, 0) } else { r2_result };

        // Mutate.

        self.x_min = u32::try_from(r1_result.0).unwrap_or(0);
        self.y_min = u32::try_from(r1_result.1).unwrap_or(0);
        self.x_max = u32::try_from(r1_result.2).unwrap_or(0);
        self.y_max = u32::try_from(r1_result.3).unwrap_or(0);

        other.x_min = u32::try_from(r2_result.0).unwrap_or(0);
        other.y_min = u32::try_from(r2_result.1).unwrap_or(0);
        other.x_max = u32::try_from(r2_result.2).unwrap_or(0);
        other.y_max = u32::try_from(r2_result.3).unwrap_or(0);
    }
}

impl From<Rectangle<Twips>> for PixelRegion {
    fn from(value: Rectangle<Twips>) -> Self {
        Self {
            x_min: value.x_min.to_pixels().floor().max(0.0) as u32,
            y_min: value.y_min.to_pixels().floor().max(0.0) as u32,
            x_max: value.x_max.to_pixels().ceil().max(0.0) as u32,
            y_max: value.y_max.to_pixels().ceil().max(0.0) as u32,
        }
    }
}

#[cfg(test)]
mod test {
    use super::{Bitmap, BitmapFormat, PixelRegion};

    fn filled_bitmap(width: u32, height: u32, fill: u8) -> Bitmap<'static> {
        let len = BitmapFormat::Rgba.length_for_size(width as usize, height as usize);
        Bitmap::new(width, height, BitmapFormat::Rgba, vec![fill; len])
    }

    #[test]
    fn set_region() {
        let mut dest = filled_bitmap(4, 4, 0x11);
        let source = filled_bitmap(2, 3, 0x22);

        dest.set_region(&source, 1, 1);

        let expected: Vec<u8> = [
            [0x11; 4], [0x11; 4], [0x11; 4], [0x11; 4], //
            [0x11; 4], [0x22; 4], [0x22; 4], [0x11; 4], //
            [0x11; 4], [0x22; 4], [0x22; 4], [0x11; 4], //
            [0x11; 4], [0x22; 4], [0x22; 4], [0x11; 4],
        ]
        .concat();

        assert_eq!(expected, dest.data());
    }

    #[test]
    fn clear_region() {
        let mut bitmap = filled_bitmap(4, 4, 0xFF);

        bitmap.clear_region(1, 1, 2, 2);

        let expected: Vec<u8> = [
            [0xFF; 4], [0xFF; 4], [0xFF; 4], [0xFF; 4], //
            [0xFF; 4], [0x00; 4], [0x00; 4], [0xFF; 4], //
            [0xFF; 4], [0x00; 4], [0x00; 4], [0xFF; 4], //
            [0xFF; 4], [0xFF; 4], [0xFF; 4], [0xFF; 4],
        ]
        .concat();

        assert_eq!(expected, bitmap.data());
    }

    #[test]
    fn set_region_full_size() {
        let mut dest = filled_bitmap(3, 2, 0x11);
        let source = filled_bitmap(3, 2, 0x22);

        dest.set_region(&source, 0, 0);

        assert_eq!(vec![0x22; 3 * 2 * 4], dest.data());
    }

    #[test]
    fn set_region_zero_sized_source() {
        let mut dest = filled_bitmap(3, 2, 0x11);
        let source = filled_bitmap(0, 0, 0x22);

        dest.set_region(&source, 1, 1);

        assert_eq!(vec![0x11; 3 * 2 * 4], dest.data());
    }

    #[test]
    fn set_region_flush_with_bottom_right_edge() {
        let mut dest = filled_bitmap(4, 4, 0x11);
        let source = filled_bitmap(2, 2, 0x22);

        // Bottom-right corner of the source lands exactly on the dest's edge.
        dest.set_region(&source, 2, 2);

        let expected: Vec<u8> = [
            [0x11; 4], [0x11; 4], [0x11; 4], [0x11; 4], //
            [0x11; 4], [0x11; 4], [0x11; 4], [0x11; 4], //
            [0x11; 4], [0x11; 4], [0x22; 4], [0x22; 4], //
            [0x11; 4], [0x11; 4], [0x22; 4], [0x22; 4],
        ]
        .concat();

        assert_eq!(expected, dest.data());
    }

    #[test]
    #[should_panic]
    fn set_region_out_of_bounds_x() {
        let mut dest = filled_bitmap(4, 4, 0x11);
        let source = filled_bitmap(2, 2, 0x22);
        dest.set_region(&source, 3, 0);
    }

    #[test]
    #[should_panic]
    fn set_region_out_of_bounds_y() {
        let mut dest = filled_bitmap(4, 4, 0x11);
        let source = filled_bitmap(2, 2, 0x22);
        dest.set_region(&source, 0, 3);
    }

    #[test]
    #[should_panic]
    fn set_region_different_formats() {
        let mut dest = filled_bitmap(4, 4, 0x11);
        let source = Bitmap::new(2, 2, BitmapFormat::Rgb, vec![0x22; 2 * 2 * 3]);
        dest.set_region(&source, 0, 0);
    }

    #[test]
    fn clear_region_zero_sized() {
        let mut bitmap = filled_bitmap(3, 2, 0xFF);
        bitmap.clear_region(1, 1, 0, 0);
        assert_eq!(vec![0xFF; 3 * 2 * 4], bitmap.data());
    }

    #[test]
    fn clear_region_full_size() {
        let mut bitmap = filled_bitmap(3, 2, 0xFF);
        bitmap.clear_region(0, 0, 3, 2);
        assert_eq!(vec![0x00; 3 * 2 * 4], bitmap.data());
    }

    #[test]
    fn clear_region_flush_with_bottom_right_edge() {
        let mut bitmap = filled_bitmap(4, 4, 0xFF);

        bitmap.clear_region(2, 2, 2, 2);

        let expected: Vec<u8> = [
            [0xFF; 4], [0xFF; 4], [0xFF; 4], [0xFF; 4], //
            [0xFF; 4], [0xFF; 4], [0xFF; 4], [0xFF; 4], //
            [0xFF; 4], [0xFF; 4], [0x00; 4], [0x00; 4], //
            [0xFF; 4], [0xFF; 4], [0x00; 4], [0x00; 4],
        ]
        .concat();

        assert_eq!(expected, bitmap.data());
    }

    #[test]
    #[should_panic]
    fn clear_region_out_of_bounds_x() {
        let mut bitmap = filled_bitmap(4, 4, 0xFF);
        bitmap.clear_region(3, 0, 2, 2);
    }

    #[test]
    #[should_panic]
    fn clear_region_out_of_bounds_y() {
        let mut bitmap = filled_bitmap(4, 4, 0xFF);
        bitmap.clear_region(0, 3, 2, 2);
    }

    #[test]
    fn intersects() {
        fn region(x: u32, y: u32, width: u32, height: u32) -> PixelRegion {
            PixelRegion::for_region(x, y, width, height)
        }

        fn test(a: PixelRegion, b: PixelRegion, expected: bool) {
            assert_eq!(
                expected,
                a.intersects(b),
                "a.intersects(b) should be {expected} for a={a:?}, b={b:?}"
            );
            assert_eq!(
                expected,
                b.intersects(a),
                "intersects should be symmetric for a={a:?}, b={b:?}"
            );
        }

        // Identical regions overlap.
        test(region(0, 0, 10, 10), region(0, 0, 10, 10), true);

        // A region always intersects itself.
        test(region(3, 4, 5, 6), region(3, 4, 5, 6), true);

        // Partial overlap on both axes.
        test(region(0, 0, 10, 10), region(5, 5, 10, 10), true);

        // One region fully contains the other.
        test(region(0, 0, 10, 10), region(2, 2, 2, 2), true);

        // Overlapping on the x axis, but not the y axis.
        test(region(0, 0, 10, 10), region(5, 20, 10, 10), false);

        // Overlapping on the y axis, but not the x axis.
        test(region(0, 0, 10, 10), region(20, 5, 10, 10), false);

        // Completely separate on both axes.
        test(region(0, 0, 10, 10), region(20, 20, 10, 10), false);

        // Touching edges (exclusive max bound) do not count as intersecting.
        test(region(0, 0, 10, 10), region(10, 0, 10, 10), false);
        test(region(0, 0, 10, 10), region(0, 10, 10, 10), false);
        test(region(0, 0, 10, 10), region(10, 10, 10, 10), false);

        // A single pixel gap between regions.
        test(region(0, 0, 10, 10), region(11, 0, 10, 10), false);

        // A single row/column of overlap counts as intersecting.
        test(region(0, 0, 10, 10), region(9, 0, 10, 10), true);
        test(region(0, 0, 10, 10), region(0, 9, 10, 10), true);

        // Single-pixel regions.
        test(
            PixelRegion::for_pixel(5, 5),
            PixelRegion::for_pixel(5, 5),
            true,
        );
        test(
            PixelRegion::for_pixel(5, 5),
            PixelRegion::for_pixel(6, 5),
            false,
        );
        test(
            PixelRegion::for_pixel(5, 5),
            PixelRegion::for_pixel(4, 5),
            false,
        );

        // Zero-sized (empty) regions never intersect anything, even themselves
        // or regions they're placed inside of.
        test(region(0, 0, 0, 0), region(0, 0, 0, 0), false);
        test(region(5, 5, 0, 0), region(0, 0, 10, 10), false);
        test(region(0, 0, 10, 0), region(0, 0, 10, 10), false);
        test(region(0, 0, 0, 10), region(0, 0, 10, 10), false);
    }

    #[test]
    fn clamp_with_intersection() {
        fn test(
            mut a: PixelRegion,
            mut b: PixelRegion,
            a_point: (i32, i32),
            b_point: (i32, i32),
            size: (i32, i32),
            expected_a: PixelRegion,
            expected_b: PixelRegion,
        ) {
            a.clamp_with_intersection(a_point, b_point, size, &mut b);

            assert_eq!(expected_a, a, "a (self) region should match");
            assert_eq!(expected_b, b, "b (other) region should match");
        }

        test(
            PixelRegion::for_whole_size(10, 10),
            PixelRegion::for_whole_size(10, 10),
            (0, 0),
            (0, 0),
            (5, 5),
            PixelRegion::for_region_i32(0, 0, 5, 5),
            PixelRegion::for_region_i32(0, 0, 5, 5),
        );

        test(
            PixelRegion::for_whole_size(10, 10),
            PixelRegion::for_whole_size(150, 150),
            (-1, -1),
            (100, 100),
            (5, 5),
            PixelRegion::for_region_i32(0, 0, 4, 4),
            PixelRegion::for_region_i32(101, 101, 4, 4),
        );

        test(
            PixelRegion::for_whole_size(10, 10),
            PixelRegion::for_whole_size(150, 150),
            (-1, -1),
            (100, 100),
            (15, 15),
            PixelRegion::for_region_i32(0, 0, 10, 10),
            PixelRegion::for_region_i32(101, 101, 10, 10),
        );

        test(
            PixelRegion::for_region(10, 10, 20, 20),
            PixelRegion::for_whole_size(150, 150),
            (15, 5),
            (0, 0),
            (15, 15),
            PixelRegion::for_region_i32(15, 10, 15, 10),
            PixelRegion::for_region_i32(0, 5, 15, 10),
        );

        test(
            PixelRegion::for_whole_size(800, 600),
            PixelRegion::for_whole_size(200, 40),
            (400, 440),
            (40, 0),
            (40, 40),
            PixelRegion::for_region_i32(400, 440, 40, 40),
            PixelRegion::for_region_i32(40, 0, 40, 40),
        );

        test(
            PixelRegion::for_whole_size(240, 180),
            PixelRegion::for_whole_size(238, 164),
            (-1, 0),
            (0, 0),
            (240, 180),
            PixelRegion::for_region_i32(0, 0, 237, 164),
            PixelRegion::for_region_i32(1, 0, 237, 164),
        );

        test(
            PixelRegion::for_whole_size(10, 10),
            PixelRegion::for_whole_size(10, 10),
            (15, 0),
            (0, 15),
            (100, 100),
            PixelRegion::for_region_i32(0, 0, 0, 0),
            PixelRegion::for_region_i32(0, 0, 0, 0),
        );
    }
}
