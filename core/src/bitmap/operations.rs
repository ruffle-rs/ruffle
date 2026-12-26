use crate::avm2::bytearray::{ByteArrayError, ByteArrayStorage};
use crate::avm2::error::{Error2006Type, make_error_2006};
use crate::avm2::vector::VectorStorage;
use crate::avm2::{Activation, Error, Value as Avm2Value};
use crate::bitmap::bitmap_data::{
    BitmapData, BitmapDataDrawError, BitmapRawData, ChannelOptions, Color, IBitmapDrawable,
    LehmerRng, ThresholdOperation,
};
use crate::bitmap::turbulence::Turbulence;
use crate::context::{RenderContext, UpdateContext};
use crate::display_object::{RenderOptions, TDisplayObject};
use gc_arena::Mutation;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, ImageError};
use ruffle_render::backend::RenderBackend;
use ruffle_render::bitmap::{PixelRegion, PixelSnapping};
use ruffle_render::commands::{CommandHandler, CommandList, RenderBlendMode};
use ruffle_render::filters::{
    DisplacementMapFilter, DisplacementMapFilterComponent, DisplacementMapFilterMode, Filter,
};
use ruffle_render::matrix::Matrix;
use ruffle_render::quality::StageQuality;
use ruffle_render::transform::Transform;
use std::cell::{Ref, RefMut};
use swf::{BlendMode, ColorTransform, Fixed8, Fixed16, Rectangle, Twips};

mod copy_on_cpu;

/// AVM1 and AVM2 have a shared set of operations they can perform on BitmapDatas.
/// Instead of directly manipulating the BitmapData in each place, they should call
/// a shared method here which will do it.
///
/// This will allow us to be able to optimise the implementations and share the
/// same code between VMs.
#[expect(clippy::too_many_arguments)]
pub fn fill_rect<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    color: u32,
) {
    let mut rect = PixelRegion::for_region_i32(x, y, width, height);
    rect.clamp(target.width(), target.height());

    if rect.width() == 0 || rect.height() == 0 {
        return;
    }

    let is_full = rect.width() == target.width() && rect.height() == target.height();

    let target = if is_full {
        // If we're filling the whole region, we can discard the gpu data
        target.overwrite_cpu_pixels_from_gpu(mc).0
    } else {
        // If we're filling a partial region, finish any gpu->cpu sync
        target.sync(renderer)
    };
    let mut write = target.borrow_mut(mc);
    let color = Color::from(color).to_premultiplied_alpha(write.transparency());

    if is_full {
        write.fill(color);
    } else {
        for y in rect.y_min..rect.y_max {
            write.set_pixel32_row_raw(rect.x_min, rect.x_max, y, color);
        }
    }
    write.set_cpu_dirty(mc, rect);
}

pub fn set_pixel32<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    x: u32,
    y: u32,
    color: u32,
) {
    if x >= target.width() || y >= target.height() {
        return;
    }
    let target = target.sync(renderer);
    let mut write = target.borrow_mut(mc);
    let transparency = write.transparency();
    write.set_pixel32_raw(
        x,
        y,
        Color::from(color).to_premultiplied_alpha(transparency),
    );
    write.set_cpu_dirty(mc, PixelRegion::for_pixel(x, y));
}

pub fn get_pixel32(target: BitmapData, renderer: &mut dyn RenderBackend, x: u32, y: u32) -> u32 {
    if x >= target.width() || y >= target.height() {
        return 0;
    }
    let read = target.read_area(PixelRegion::for_pixel(x, y), renderer);
    if read.transparency() {
        read.get_pixel32_raw(x, y).to_un_multiplied_alpha().into()
    } else {
        read.get_pixel32_raw(x, y).into()
    }
}

pub fn set_pixel<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    x: u32,
    y: u32,
    color: Color,
) {
    if x >= target.width() || y >= target.height() {
        return;
    }
    let target = target.sync(renderer);
    let mut write = target.borrow_mut(mc);

    if write.transparency() {
        let current_alpha = write.get_pixel32_raw(x, y).alpha();
        let color = color.with_alpha(current_alpha).to_premultiplied_alpha(true);
        write.set_pixel32_raw(x, y, color);
    } else {
        write.set_pixel32_raw(x, y, color.with_alpha(0xFF));
    }
    write.set_cpu_dirty(mc, PixelRegion::for_pixel(x, y));
}

pub fn get_pixel(target: BitmapData, renderer: &mut dyn RenderBackend, x: u32, y: u32) -> u32 {
    if x >= target.width() || y >= target.height() {
        return 0;
    }
    let read = target.read_area(PixelRegion::for_pixel(x, y), renderer);
    read.get_pixel32_raw(x, y)
        .to_un_multiplied_alpha()
        .with_alpha(0x0)
        .into()
}
pub fn flood_fill<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    x: u32,
    y: u32,
    color: u32,
) -> bool {
    if x >= target.width() || y >= target.height() {
        return false;
    }
    let target = target.sync(renderer);
    let mut write = target.borrow_mut(mc);
    let expected_color = write.get_pixel32_raw(x, y);
    let replace_color = Color::from(color).to_premultiplied_alpha(write.transparency());

    if expected_color == replace_color {
        // If we try to replace X with X, we'll infinite loop
        return false;
    }

    let mut pending = vec![(x, y)];
    let mut dirty_region = PixelRegion::for_pixel(x, y);

    while !pending.is_empty() {
        if let Some((x, y)) = pending.pop() {
            let old_color = write.get_pixel32_raw(x, y);
            if old_color == expected_color {
                if x > 0 {
                    pending.push((x - 1, y));
                }
                if y > 0 {
                    pending.push((x, y - 1));
                }
                if x < write.width() - 1 {
                    pending.push((x + 1, y))
                }
                if y < write.height() - 1 {
                    pending.push((x, y + 1));
                }
                write.set_pixel32_raw(x, y, replace_color);
                dirty_region.encompass(x, y);
            }
        }
    }
    write.set_cpu_dirty(mc, dirty_region);
    true
}

pub fn noise<'gc>(
    mc: &Mutation<'gc>,
    target: BitmapData<'gc>,
    seed: i32,
    low: u8,
    high: u8,
    channel_options: ChannelOptions,
    gray_scale: bool,
) {
    let (target, _) = target.overwrite_cpu_pixels_from_gpu(mc);
    let mut write = target.borrow_mut(mc);
    let transparency = write.transparency();

    let true_seed = if seed <= 0 {
        (-seed + 1) as u32
    } else {
        seed as u32
    };

    let mut rng = LehmerRng::with_seed(true_seed);

    for y in 0..write.height() {
        for x in 0..write.width() {
            let pixel_color = if gray_scale {
                let gray = rng.random_range(low..high);
                let alpha = if transparency && channel_options.contains(ChannelOptions::ALPHA) {
                    rng.random_range(low..high)
                } else {
                    255
                };

                Color::rgba(gray, gray, gray, alpha)
            } else {
                let r = if channel_options.contains(ChannelOptions::RED) {
                    rng.random_range(low..high)
                } else {
                    0
                };

                let g = if channel_options.contains(ChannelOptions::GREEN) {
                    rng.random_range(low..high)
                } else {
                    0
                };

                let b = if channel_options.contains(ChannelOptions::BLUE) {
                    rng.random_range(low..high)
                } else {
                    0
                };

                let a = if transparency && channel_options.contains(ChannelOptions::ALPHA) {
                    rng.random_range(low..high)
                } else {
                    255
                };

                Color::rgba(r, g, b, a)
            };

            write.set_pixel32_raw(x, y, pixel_color.to_premultiplied_alpha(transparency));
        }
    }
    let region = PixelRegion::for_whole_size(write.width(), write.height());
    write.set_cpu_dirty(mc, region)
}

#[expect(clippy::too_many_arguments)]
pub fn perlin_noise<'gc>(
    mc: &Mutation<'gc>,
    target: BitmapData<'gc>,
    base: (f64, f64),
    num_octaves: usize,
    random_seed: i64,
    stitch: bool,
    fractal_noise: bool,
    channel_options: ChannelOptions,
    grayscale: bool,
    offsets: Vec<(f64, f64)>, // must contain `num_octaves` values
) {
    let (target, _) = target.overwrite_cpu_pixels_from_gpu(mc);
    let mut write = target.borrow_mut(mc);

    let turb = Turbulence::from_seed(random_seed);

    let base_freq = (
        if base.0 == 0.0 { 0.0 } else { 1.0 / base.0 },
        if base.1 == 0.0 { 0.0 } else { 1.0 / base.1 },
    );

    for y in 0..write.height() {
        for x in 0..write.width() {
            let px = x as f64;
            let py = y as f64;

            let mut noise = [0.0; 4];

            // grayscale mode is different enough to warrant its own branch
            if grayscale {
                noise[0] = turb.turbulence(
                    0,
                    (px, py),
                    base_freq,
                    num_octaves,
                    fractal_noise,
                    stitch,
                    (0.0, 0.0),
                    (write.width() as f64, write.height() as f64),
                    &offsets,
                );

                noise[1] = noise[0];
                noise[2] = noise[0];

                noise[3] = if channel_options.contains(ChannelOptions::ALPHA) {
                    turb.turbulence(
                        1,
                        (px, py),
                        base_freq,
                        num_octaves,
                        fractal_noise,
                        stitch,
                        (0.0, 0.0),
                        (write.width() as f64, write.height() as f64),
                        &offsets,
                    )
                } else {
                    1.0
                };
            } else {
                // Flash seems to pass the `color_channel` parameter to `turbulence`
                // somewhat strangely. It's not always r=0, g=1, b=2, a=3; instead,
                // it skips incrementing the parameter after channels that are
                // not included in `channel_options`.
                let mut channel = 0;

                for (c, noise_c) in noise.iter_mut().enumerate() {
                    // this will work both in fractal_sum and turbulence "modes",
                    // because of the saturating conversion to u8
                    *noise_c = if c == 3 { 1.0 } else { -1.0 };

                    // `c` is always in 0..4, so `1 << c` is never actually truncated here
                    let c = ChannelOptions::from_bits_truncate(1 << c);
                    if channel_options.contains(c) {
                        *noise_c = turb.turbulence(
                            channel,
                            (px, py),
                            base_freq,
                            num_octaves,
                            fractal_noise,
                            stitch,
                            (0.0, 0.0),
                            (write.width() as f64, write.height() as f64),
                            &offsets,
                        );
                        channel += 1;
                    }
                }
            }

            let mut color = [0_u8; 4];
            for chan in 0..4 {
                // This is precisely how Adobe Flash converts the -1..1 or 0..1 floats to u8.
                // Please don't touch, it was difficult to figure out the exact method. :)
                color[chan] = (if fractal_noise {
                    // Yes, the + 0.5 for correct (nearest) rounding is done before the division by 2.0,
                    // making it technically less correct (I think), but this is how it is!
                    ((noise[chan] * 255.0 + 255.0) + 0.5) / 2.0
                } else {
                    (noise[chan] * 255.0) + 0.5
                }) as u8;
            }

            if !write.transparency() {
                color[3] = 255;
            }

            write.set_pixel32_raw(x, y, Color::rgba(color[0], color[1], color[2], color[3]));
        }
    }
    let region = PixelRegion::for_whole_size(write.width(), write.height());
    write.set_cpu_dirty(mc, region)
}

#[expect(clippy::too_many_arguments)]
pub fn copy_channel<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    dest_point: (i32, i32),
    src_rect: (i32, i32, i32, i32),
    source_bitmap: BitmapData<'gc>,
    source_channel: i32,
    dest_channel: i32,
) {
    let (min_x, min_y) = dest_point;
    let (src_min_x, src_min_y, src_width, src_height) = src_rect;

    let channel_shift: Option<u32> = match source_channel {
        // red
        1 => Some(16),
        // green
        2 => Some(8),
        // blue
        4 => Some(0),
        // alpha
        8 => Some(24),
        _ => None,
    };
    let transparency = target.transparency();

    let mut source_region =
        PixelRegion::for_whole_size(source_bitmap.width(), source_bitmap.height());
    let mut dest_region = PixelRegion::for_whole_size(target.width(), target.height());
    dest_region.clamp_with_intersection(
        (min_x, min_y),
        (src_min_x, src_min_y),
        (src_width, src_height),
        &mut source_region,
    );

    if dest_region.width() == 0 || dest_region.height() == 0 {
        return;
    }

    let source = if source_bitmap.ptr_eq(target) {
        None
    } else {
        Some(source_bitmap.read_area(source_region, renderer))
    };

    let target = target.sync(renderer);
    let mut write = target.borrow_mut(mc);

    for y in 0..dest_region.height().min(source_region.height()) {
        for x in 0..dest_region.width().min(source_region.width()) {
            let dst_x = dest_region.x_min + x;
            let dst_y = dest_region.y_min + y;
            let src_x = source_region.x_min + x;
            let src_y = source_region.y_min + y;

            let original_color: u32 = write
                .get_pixel32_raw(dst_x, dst_y)
                .to_un_multiplied_alpha()
                .into();

            let source_color: u32 = if let Some(source) = &source {
                source
                    .get_pixel32_raw(src_x, src_y)
                    .to_un_multiplied_alpha()
                    .into()
            } else {
                write
                    .get_pixel32_raw(src_x, src_y)
                    .to_un_multiplied_alpha()
                    .into()
            };

            let source_part = if let Some(shift) = channel_shift {
                (source_color >> shift) & 0xFF
            } else {
                0
            };

            let result_color: u32 = match dest_channel {
                // red
                1 => (original_color & 0xFF00FFFF) | (source_part << 16),
                // green
                2 => (original_color & 0xFFFF00FF) | (source_part << 8),
                // blue
                4 => (original_color & 0xFFFFFF00) | source_part,
                // alpha
                8 => (original_color & 0x00FFFFFF) | (source_part << 24),
                _ => original_color,
            };

            write.set_pixel32_raw(
                dst_x,
                dst_y,
                Color::from(result_color).to_premultiplied_alpha(transparency),
            );
        }
    }

    write.set_cpu_dirty(mc, dest_region);
}

#[expect(clippy::too_many_arguments)]
pub fn color_transform<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    x_min: u32,
    y_min: u32,
    x_max: u32,
    y_max: u32,
    color_transform: &ColorTransform,
) {
    // Flash bug: applying a color transform with only an alpha multiplier > 1 has no effect.
    if color_transform.r_multiply == Fixed8::ONE
        && color_transform.g_multiply == Fixed8::ONE
        && color_transform.b_multiply == Fixed8::ONE
        && color_transform.a_multiply >= Fixed8::ONE
        && color_transform.r_add == 0
        && color_transform.g_add == 0
        && color_transform.b_add == 0
        && color_transform.a_add == 0
    {
        return;
    }

    // Clamp both min and max coordinates to target size to enforce invariants
    let x_min = x_min.min(target.width());
    let y_min = y_min.min(target.height());
    let x_max = x_max.min(target.width());
    let y_max = y_max.min(target.height());

    if x_max == 0 || y_max == 0 || x_min == x_max || y_min == y_max {
        return;
    }

    let target = target.sync(renderer);
    let mut write = target.borrow_mut(mc);
    let transparency = write.transparency();

    for y in y_min..y_max {
        for x in x_min..x_max {
            let color = write.get_pixel32_raw(x, y).to_un_multiplied_alpha();

            let color = color_transform * swf::Color::from(color);

            write.set_pixel32_raw(
                x,
                y,
                Color::from(color).to_premultiplied_alpha(transparency),
            )
        }
    }
    write.set_cpu_dirty(
        mc,
        PixelRegion::encompassing_pixels((x_min, y_min), (x_max - 1, y_max - 1)),
    );
}

/// Sets a row of pixels for `threshold`, and returns how many of them passed the test.
///
/// Each item is the colour to test, the colour to use if the test fails, and the pixel to set.
fn threshold_row<'a>(
    row: impl Iterator<Item = (Color, Color, &'a mut Color)>,
    operation: ThresholdOperation,
    masked_threshold: u32,
    colour: Color,
    mask: u32,
) -> u32 {
    fn set_pixels<'a>(
        row: impl Iterator<Item = (Color, Color, &'a mut Color)>,
        colour: Color,
        test: impl Fn(u32) -> bool,
    ) -> u32 {
        let mut modified_count = 0;
        for (source_color, other_color, dest) in row {
            // If the test, as defined by the operation pass then set to input colour
            let passed = test(source_color.into());
            modified_count += u32::from(passed);
            *dest = if passed { colour } else { other_color };
        }
        modified_count
    }

    // Picking the comparison outside of the loop allows the loop to be vectorized.
    let t = masked_threshold;
    match operation {
        ThresholdOperation::Equals => set_pixels(row, colour, |v| v & mask == t),
        ThresholdOperation::NotEquals => set_pixels(row, colour, |v| v & mask != t),
        ThresholdOperation::LessThan => set_pixels(row, colour, |v| v & mask < t),
        ThresholdOperation::LessThanOrEquals => set_pixels(row, colour, |v| v & mask <= t),
        ThresholdOperation::GreaterThan => set_pixels(row, colour, |v| v & mask > t),
        ThresholdOperation::GreaterThanOrEquals => set_pixels(row, colour, |v| v & mask >= t),
    }
}

#[expect(clippy::too_many_arguments)]
pub fn threshold<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    source_bitmap: BitmapData<'gc>,
    src_rect: (i32, i32, i32, i32),
    dest_point: (i32, i32),
    operation: ThresholdOperation,
    threshold: u32,
    colour: u32,
    mask: u32,
    copy_source: bool,
) -> u32 {
    // Pre-compute the masked threshold
    let masked_threshold = threshold & mask;

    // Extract coords
    let (src_min_x, src_min_y, src_width, src_height) = src_rect;
    let (dest_min_x, dest_min_y) = dest_point;

    // The number of modified pixels
    // This doesn't seem to include pixels changed due to copy_source
    let mut modified_count = 0;
    let mut dirty_area: Option<PixelRegion> = None;

    let mut source_region =
        PixelRegion::for_whole_size(source_bitmap.width(), source_bitmap.height());
    let mut dest_region = PixelRegion::for_whole_size(target.width(), target.height());
    dest_region.clamp_with_intersection(
        (dest_min_x, dest_min_y),
        (src_min_x, src_min_y),
        (src_width, src_height),
        &mut source_region,
    );

    if dest_region.width() == 0 || dest_region.height() == 0 {
        return 0;
    }

    let source = if source_bitmap.ptr_eq(target) {
        None
    } else {
        Some(source_bitmap.read_area(source_region, renderer))
    };

    let target = target.sync(renderer);
    let mut write = target.borrow_mut(mc);

    // A pixel that is copied onto itself doesn't change
    let in_place = source.is_none() && source_region == dest_region;
    let copy_source = copy_source && !in_place;

    // [NA] Spot the bug? We don't set the alpha to 0xFF for opaque BMDs. Yay flash.
    let colour = Color::from(colour).to_premultiplied_alpha(true);

    let width = dest_region.width() as usize;
    let dest_stride = write.width();
    let source_stride = source.as_ref().map_or(dest_stride, |source| source.width());
    let pixels = write.raw_pixels_mut();

    // Check each pixel
    for y in 0..dest_region.height() {
        let dest_y = dest_region.y_min + y;
        let dest_start = (dest_region.x_min + dest_y * dest_stride) as usize;
        let source_y = source_region.y_min + y;
        let source_start = (source_region.x_min + source_y * source_stride) as usize;

        // Extract source colour
        // If the test fails, but copy_source is true then take the colour from the source
        // [NA] Spot the bug? We don't set the alpha to 0xFF for opaque BMDs. Yay flash.
        let count = if let Some(source) = &source {
            let source = &source.raw_pixels()[source_start..][..width];
            let row = source.iter().zip(&mut pixels[dest_start..][..width]);
            let row = row.map(|(&src, dest)| (src, if copy_source { src } else { *dest }, dest));
            threshold_row(row, operation, masked_threshold, colour, mask)
        } else if in_place {
            let row = pixels[dest_start..][..width].iter_mut();
            let row = row.map(|pixel| (*pixel, *pixel, pixel));
            threshold_row(row, operation, masked_threshold, colour, mask)
        } else {
            // The regions can overlap, so a pixel that was just set can be read again
            let set_pixel = |x| {
                let src = pixels[source_start + x];
                let dest = &mut pixels[dest_start + x];
                let row = std::iter::once((src, if copy_source { src } else { *dest }, dest));
                threshold_row(row, operation, masked_threshold, colour, mask)
            };
            (0..width).map(set_pixel).sum()
        };

        modified_count += count;
        if count > 0 || copy_source {
            let row = PixelRegion::for_region(dest_region.x_min, dest_y, dest_region.width(), 1);
            dirty_area.get_or_insert(row).union(row);
        }
    }

    if let Some(dirty_area) = dirty_area {
        write.set_cpu_dirty(mc, dirty_area);
    }

    modified_count
}

pub fn scroll<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    x: i32,
    y: i32,
) {
    let width = target.width() as i32;
    let height = target.height() as i32;

    if (x == 0 && y == 0) || x.abs() >= width || y.abs() >= height {
        return; // no-op
    }

    // since this is an "in-place copy", we have to iterate from bottom to top
    // when scrolling downwards - so if y is positive
    let reverse_y = y > 0;
    // and if only scrolling horizontally, we have to iterate from right to left
    // when scrolling right - so if x is positive
    let reverse_x = y == 0 && x > 0;

    // iteration ranges to use as source for the copy, from is inclusive, to is exclusive
    let y_from = if reverse_y { height - y - 1 } else { -y };
    let y_to = if reverse_y { -1 } else { height };
    let dy = if reverse_y { -1 } else { 1 };

    let x_from = if reverse_x {
        // we know x > 0
        width - x - 1
    } else {
        // x can be any sign
        (-x).max(0)
    };
    let x_to = if reverse_x { -1 } else { width.min(width - x) };
    let dx = if reverse_x { -1 } else { 1 };

    let target = target.sync(renderer);
    let mut write = target.borrow_mut(mc);

    let mut src_y = y_from;
    while src_y != y_to {
        let mut src_x = x_from;
        while src_x != x_to {
            let color = write.get_pixel32_raw(src_x as u32, src_y as u32);
            write.set_pixel32_raw((src_x + x) as u32, (src_y + y) as u32, color);
            src_x += dx;
        }
        src_y += dy;
    }

    let region = PixelRegion::for_whole_size(write.width(), write.height());
    write.set_cpu_dirty(mc, region)
}

pub fn palette_map<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    source_bitmap: BitmapData<'gc>,
    src_rect: (i32, i32, i32, i32),
    dest_point: (i32, i32),
    channel_arrays: ([u32; 256], [u32; 256], [u32; 256], [u32; 256]),
) {
    let (src_min_x, src_min_y, src_width, src_height) = src_rect;
    let (dest_min_x, dest_min_y) = dest_point;

    let mut source_region =
        PixelRegion::for_whole_size(source_bitmap.width(), source_bitmap.height());
    let mut dest_region = PixelRegion::for_whole_size(target.width(), target.height());
    dest_region.clamp_with_intersection(
        (dest_min_x, dest_min_y),
        (src_min_x, src_min_y),
        (src_width, src_height),
        &mut source_region,
    );

    if dest_region.width() == 0 || dest_region.height() == 0 {
        return;
    }

    let source = if source_bitmap.ptr_eq(target) {
        None
    } else {
        Some(source_bitmap.read_area(source_region, renderer))
    };

    let target = target.sync(renderer);
    let mut write = target.borrow_mut(mc);

    for y in 0..dest_region.height() {
        for x in 0..dest_region.width() {
            let dest_x = dest_region.x_min + x;
            let dest_y = dest_region.y_min + y;
            let src_x = source_region.x_min + x;
            let src_y = source_region.y_min + y;

            let source_color = if let Some(source) = &source {
                source
                    .get_pixel32_raw(src_x, src_y)
                    .to_un_multiplied_alpha()
            } else {
                write.get_pixel32_raw(src_x, src_y).to_un_multiplied_alpha()
            };

            let r = channel_arrays.0[source_color.red() as usize];
            let g = channel_arrays.1[source_color.green() as usize];
            let b = channel_arrays.2[source_color.blue() as usize];
            let a = channel_arrays.3[source_color.alpha() as usize];

            let sum = u32::wrapping_add(u32::wrapping_add(r, g), u32::wrapping_add(b, a));
            let mix_color = Color::from(sum).to_premultiplied_alpha(write.transparency());

            write.set_pixel32_raw(dest_x, dest_y, mix_color);
        }
    }

    write.set_cpu_dirty(mc, dest_region);
}

/// Compare two BitmapData objects.
/// Returns `None` if the bitmaps are equivalent.
pub fn compare<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    left: BitmapData<'gc>,
    right: BitmapData<'gc>,
) -> Option<BitmapData<'gc>> {
    // This function expects that the two bitmaps have the same dimensions.
    // TODO: Relax this assumption and return a special value instead?
    debug_assert_eq!(left.width(), right.width());
    debug_assert_eq!(left.height(), right.height());

    // Sync both before borrowing, as they may be the same bitmap.
    let left = left.sync(renderer);
    let right = right.sync(renderer);
    let left = left.borrow();
    let right = right.borrow();

    let mut different = false;
    let pixels = left
        .pixels()
        .iter()
        .zip(right.pixels())
        .map(|(bitmap_pixel, other_pixel)| {
            let bitmap_pixel = bitmap_pixel.to_un_multiplied_alpha();
            let other_pixel = other_pixel.to_un_multiplied_alpha();
            if bitmap_pixel == other_pixel {
                Color::rgba(0, 0, 0, 0)
            } else if bitmap_pixel.with_alpha(0) != other_pixel.with_alpha(0) {
                different = true;
                Color::rgba(
                    bitmap_pixel.red().wrapping_sub(other_pixel.red()),
                    bitmap_pixel.green().wrapping_sub(other_pixel.green()),
                    bitmap_pixel.blue().wrapping_sub(other_pixel.blue()),
                    0xff,
                )
            } else {
                different = true;
                let alpha = bitmap_pixel.alpha().wrapping_sub(other_pixel.alpha());
                Color::rgba(alpha, alpha, alpha, alpha)
            }
        })
        .collect();

    if different {
        Some(BitmapData::new_with_pixels(
            mc,
            left.width(),
            left.height(),
            true,
            pixels,
        ))
    } else {
        None
    }
}

pub fn hit_test_point(
    renderer: &mut dyn RenderBackend,
    target: BitmapData,
    alpha_threshold: u8,
    test_point: (i32, i32),
) -> bool {
    if target.is_point_in_bounds(test_point.0, test_point.1) {
        let x = test_point.0 as u32;
        let y = test_point.1 as u32;
        target
            .read_area(PixelRegion::for_pixel(x, y), renderer)
            .get_pixel32_raw(x, y)
            .alpha()
            // If `alpha_threshold` is 0, consider it to be 1.
            >= alpha_threshold.max(1)
    } else {
        false
    }
}

pub fn hit_test_rectangle(
    renderer: &mut dyn RenderBackend,
    target: BitmapData,
    alpha_threshold: u8,
    top_left: (i32, i32),
    size: (i32, i32),
) -> bool {
    let mut region = PixelRegion::for_region_i32(top_left.0, top_left.1, size.0, size.1);
    region.clamp(target.width(), target.height());
    let read = target.read_area(region, renderer);

    for y in region.y_min..region.y_max {
        for x in region.x_min..region.x_max {
            if read.get_pixel32_raw(x, y).alpha() >= alpha_threshold {
                return true;
            }
        }
    }
    false
}

pub fn hit_test_bitmapdata<'gc>(
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    self_point: (i32, i32),
    self_threshold: u8,
    test: BitmapData<'gc>,
    test_point: (i32, i32),
    test_threshold: u8,
) -> bool {
    let xd = test_point.0 - self_point.0;
    let yd = test_point.1 - self_point.1;
    let self_width = target.width() as i32;
    let self_height = target.height() as i32;
    let test_width = test.width() as i32;
    let test_height = test.height() as i32;
    let (self_x0, test_x0, width) = if xd < 0 {
        (
            0,
            (-xd) as u32,
            self_width.min(test_width + xd).max(0) as u32,
        )
    } else {
        (xd as u32, 0, test_width.min(self_width - xd).max(0) as u32)
    };
    let (self_y0, test_y0, height) = if yd < 0 {
        (
            0,
            (-yd) as u32,
            self_height.min(test_height + yd).max(0) as u32,
        )
    } else {
        (
            yd as u32,
            0,
            test_height.min(self_height - yd).max(0) as u32,
        )
    };

    let target = target.read_area(
        PixelRegion::for_region(self_x0, self_y0, width, height),
        renderer,
    );
    let test = test.read_area(
        PixelRegion::for_region(test_x0, test_y0, width, height),
        renderer,
    );

    for x in 0..width {
        for y in 0..height {
            let self_is_opaque =
                target.get_pixel32_raw(self_x0 + x, self_y0 + y).alpha() >= self_threshold;
            let test_is_opaque =
                test.get_pixel32_raw(test_x0 + x, test_y0 + y).alpha() >= test_threshold;
            if self_is_opaque && test_is_opaque {
                return true;
            }
        }
    }
    false
}

pub fn color_bounds_rect(
    renderer: &mut dyn RenderBackend,
    target: BitmapData,
    find_color: bool,
    mut mask: u32,
    mut color: u32,
) -> (u32, u32, u32, u32) {
    let mut min_x = target.width();
    let mut max_x = 0;
    let mut min_y = target.height();
    let mut max_y = 0;

    let target = target.sync(renderer).borrow();

    // We need to work in the same colorspace (premult) - but that means the color won't always match for opaque BMD
    // Let's just cheat it by pretending the alpha is part of the mask, that way it'll essentially ignore it (as it's always 0xFF)
    // For transparent ones, we kinda get this for free. If they specified alpha, they need to add alpha to the mask.
    // If they didn't specify alpha, it'll premult down to 0, and match everything (in FP too)
    if !target.transparency() {
        mask |= 0xFF000000;
    }
    color = Color::bgra_u32(color)
        .to_premultiplied_alpha(target.transparency())
        .to_bgra_u32();

    for x in 0..target.width() {
        for y in 0..target.height() {
            let pixel_raw: u32 = target.get_pixel32_raw(x, y).into();
            let color_matches = if find_color {
                (pixel_raw & mask) == color
            } else {
                (pixel_raw & mask) != color
            };

            if color_matches {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }

    // Flash treats a match of (0, 0) alone as none.
    if max_x > 0 || max_y > 0 {
        let x = min_x;
        let y = min_y;
        let w = max_x - min_x + 1;
        let h = max_y - min_y + 1;
        (x, y, w, h)
    } else {
        (0, 0, 0, 0)
    }
}

pub fn merge<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    source_bitmap: BitmapData<'gc>,
    src_rect: (i32, i32, i32, i32),
    dest_point: (i32, i32),
    rgba_mult: (i32, i32, i32, i32),
) {
    let (src_min_x, src_min_y, src_width, src_height) = src_rect;
    let (dest_min_x, dest_min_y) = dest_point;
    let transparency = target.transparency();

    let mut source_region =
        PixelRegion::for_whole_size(source_bitmap.width(), source_bitmap.height());
    let mut dest_region = PixelRegion::for_whole_size(target.width(), target.height());
    dest_region.clamp_with_intersection(
        (dest_min_x, dest_min_y),
        (src_min_x, src_min_y),
        (src_width, src_height),
        &mut source_region,
    );

    if dest_region.width() == 0 || dest_region.height() == 0 {
        return;
    }

    let source = if source_bitmap.ptr_eq(target) {
        None
    } else {
        Some(source_bitmap.read_area(source_region, renderer))
    };

    let target = target.sync(renderer);
    let mut write = target.borrow_mut(mc);

    for y in 0..dest_region.height() {
        for x in 0..dest_region.width() {
            let dest_x = dest_region.x_min + x;
            let dest_y = dest_region.y_min + y;
            let src_x = source_region.x_min + x;
            let src_y = source_region.y_min + y;

            let source_color = if let Some(source) = &source {
                source
                    .get_pixel32_raw(src_x, src_y)
                    .to_un_multiplied_alpha()
            } else {
                write.get_pixel32_raw(src_x, src_y).to_un_multiplied_alpha()
            };

            let dest_color = write
                .get_pixel32_raw(dest_x, dest_y)
                .to_un_multiplied_alpha();

            let red_mult = rgba_mult.0.clamp(0, 256) as u16;
            let green_mult = rgba_mult.1.clamp(0, 256) as u16;
            let blue_mult = rgba_mult.2.clamp(0, 256) as u16;
            let alpha_mult = rgba_mult.3.clamp(0, 256) as u16;

            let red = (source_color.red() as u16 * red_mult
                + dest_color.red() as u16 * (256 - red_mult))
                / 256;
            let green = (source_color.green() as u16 * green_mult
                + dest_color.green() as u16 * (256 - green_mult))
                / 256;
            let blue = (source_color.blue() as u16 * blue_mult
                + dest_color.blue() as u16 * (256 - blue_mult))
                / 256;
            let alpha = (source_color.alpha() as u16 * alpha_mult
                + dest_color.alpha() as u16 * (256 - alpha_mult))
                / 256;

            let mix_color = Color::rgba(red as u8, green as u8, blue as u8, alpha as u8);

            write.set_pixel32_raw(
                dest_x,
                dest_y,
                mix_color.to_premultiplied_alpha(transparency),
            );
        }
    }

    write.set_cpu_dirty(mc, dest_region);
}

pub fn copy_pixels<'gc>(
    context: &mut UpdateContext<'gc>,
    target: BitmapData<'gc>,
    source_bitmap: BitmapData<'gc>,
    src_rect: (i32, i32, i32, i32),
    dest_point: (i32, i32),
    merge_alpha: bool,
) {
    let (src_min_x, src_min_y, src_width, src_height) = src_rect;
    let (dest_min_x, dest_min_y) = dest_point;
    let transparency = target.transparency();
    let source_transparency = source_bitmap.transparency();

    let mut source_region =
        PixelRegion::for_whole_size(source_bitmap.width(), source_bitmap.height());
    let mut dest_region = PixelRegion::for_whole_size(target.width(), target.height());
    dest_region.clamp_with_intersection(
        (dest_min_x, dest_min_y),
        (src_min_x, src_min_y),
        (src_width, src_height),
        &mut source_region,
    );

    if dest_region.width() == 0 || dest_region.height() == 0 {
        return;
    }

    copy_on_cpu(
        context.gc(),
        context.renderer,
        source_bitmap,
        target,
        source_region,
        dest_region,
        (source_transparency && !transparency) || merge_alpha,
    );
}

#[expect(clippy::too_many_arguments)]
pub fn copy_pixels_with_alpha_source<'gc>(
    context: &mut UpdateContext<'gc>,
    target: BitmapData<'gc>,
    source_bitmap: BitmapData<'gc>,
    src_rect: (i32, i32, i32, i32),
    dest_point: (i32, i32),
    alpha_bitmap: BitmapData<'gc>,
    alpha_point: (i32, i32),
    merge_alpha: bool,
) {
    if source_bitmap.ptr_eq(alpha_bitmap)
        && alpha_point.0 == src_rect.0
        && alpha_point.1 == src_rect.1
    {
        copy_pixels(
            context,
            target,
            source_bitmap,
            src_rect,
            dest_point,
            merge_alpha,
        );
        return;
    }

    let (src_min_x, src_min_y, src_width, src_height) = src_rect;
    let (dest_min_x, dest_min_y) = dest_point;

    let mut dest_region = PixelRegion::encompassing_pixels_i32(
        ((dest_min_x), (dest_min_y)),
        ((dest_min_x + src_width), (dest_min_y + src_height)),
    );
    dest_region.clamp(target.width(), target.height());

    if dest_region.width() == 0 || dest_region.height() == 0 {
        // Either the destination rectangle was entirely out of bounds,
        // or the source rectangle's width or height was zero.
        return;
    }

    let transparency = target.transparency();
    let source_transparency = source_bitmap.transparency();
    let alpha_transparency = alpha_bitmap.transparency();

    let mut source_region =
        PixelRegion::for_region_i32(src_min_x, src_min_y, src_width, src_height);
    source_region.clamp(source_bitmap.width(), source_bitmap.height());
    let source_bitmap = if source_bitmap.ptr_eq(target) {
        None
    } else {
        Some(source_bitmap.read_area(source_region, context.renderer))
    };

    let mut alpha_region =
        PixelRegion::for_region_i32(alpha_point.0, alpha_point.1, src_width, src_height);
    alpha_region.clamp(alpha_bitmap.width(), alpha_bitmap.height());
    let alpha_bitmap = if alpha_bitmap.ptr_eq(target) {
        None
    } else {
        Some(alpha_bitmap.read_area(alpha_region, context.renderer))
    };

    let target = target.sync(context.renderer);
    let mut write = target.borrow_mut(context.gc());

    for src_y in src_min_y..(src_min_y + src_height) {
        for src_x in src_min_x..(src_min_x + src_width) {
            let dest_x = src_x - src_min_x + dest_min_x;
            let dest_y = src_y - src_min_y + dest_min_y;

            if !write.is_point_in_bounds(dest_x, dest_y) {
                continue;
            }

            let source_color = if let Some(source_bitmap) = &source_bitmap {
                if !source_bitmap.is_point_in_bounds(src_x, src_y) {
                    continue;
                }
                source_bitmap.get_pixel32_raw(src_x as u32, src_y as u32)
            } else {
                if !write.is_point_in_bounds(src_x, src_y) {
                    continue;
                }
                write.get_pixel32_raw(src_x as u32, src_y as u32)
            };

            let mut dest_color = write.get_pixel32_raw(dest_x as u32, dest_y as u32);

            let alpha_x = src_x - src_min_x + alpha_point.0;
            let alpha_y = src_y - src_min_y + alpha_point.1;

            let final_alpha = if alpha_transparency {
                let a = if let Some(alpha_bitmap) = &alpha_bitmap {
                    if !alpha_bitmap.is_point_in_bounds(alpha_x, alpha_y) {
                        continue;
                    }
                    alpha_bitmap
                        .get_pixel32_raw(alpha_x as u32, alpha_y as u32)
                        .alpha()
                } else {
                    if !write.is_point_in_bounds(alpha_x, alpha_y) {
                        continue;
                    }
                    write
                        .get_pixel32_raw(alpha_x as u32, alpha_y as u32)
                        .alpha()
                };

                if source_transparency {
                    // A fully opaque alpha pixel leaves the source alpha untouched.
                    if a == 255 {
                        source_color.alpha()
                    } else {
                        ((a as u16 * source_color.alpha() as u16) >> 8) as u8
                    }
                } else {
                    a
                }
            } else if source_transparency {
                source_color.alpha()
            } else {
                255
            };

            // there could be a faster or more accurate way to do this,
            // (without converting to floats and back, twice),
            // but for now this should suffice
            let a = source_color.alpha() as f64 / 255.0;
            let r = (source_color.red() as f64 / a).round() as u8;
            let g = (source_color.green() as f64 / a).round() as u8;
            let b = (source_color.blue() as f64 / a).round() as u8;
            let intermediate_color = Color::rgba(r, g, b, source_color.alpha())
                .with_alpha(final_alpha)
                .to_premultiplied_alpha(true);

            // there are some interesting conditions in the following
            // lines, these are a result of comparing the output in
            // many parameter combinations with that of Adobe's player,
            // and finding patterns in the differences.
            dest_color = if merge_alpha || !transparency {
                dest_color.blend_over(&intermediate_color)
            } else {
                intermediate_color
            };

            write.set_pixel32_raw(dest_x as u32, dest_y as u32, dest_color);
        }
    }
    write.set_cpu_dirty(context.gc(), dest_region);
}

/// Where Flash Player reports the area that a filter affects when its source
/// rectangle doesn't overlap the bitmap, on both axes.
const NO_OVERLAP_POSITION: i32 = (1 << 27) - 1;

/// How much a blur of size 1 grows a rectangle by in total, for each quality.
/// These values were found by Dinnerbone and MrCheeze, and have to be f32s to
/// match Flash Player.
const BLUR_GROWTH_PER_QUALITY: [f32; 16] = [
    0.0, 1.0, 2.1, 2.7, 3.1, 3.5, 3.8, 4.0, 4.2, 4.4, 4.6, 5.0, 6.0, 6.0, 7.0, 7.0,
];

/// How far the area that a filter affects reaches beyond each side of its
/// source rectangle.
struct FilterMargins {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    /// Whether the area is clipped to the bitmap.
    clip: bool,
}

impl FilterMargins {
    /// The margins of a filter that grows its source rectangle by the same
    /// amount on opposite sides, like a blur or a glow.
    ///
    /// ```text
    ///  <-x->                    <-x->
    /// ┌──────────────────────────────┐ ˄
    /// │                              │ y
    /// │     ┌──────────────────┐     │ ˅
    /// │     │ source rectangle │     │
    /// │     └──────────────────┘     │ ˄
    /// │                              │ y
    /// └──────────────────────────────┘ ˅
    /// ```
    fn symmetric(x: i32, y: i32) -> Self {
        Self {
            left: x,
            top: y,
            right: x,
            bottom: y,
            clip: false,
        }
    }

    /// The margins of a filter that draws its blurred source offset by
    /// `distance` at `angle`, and for a bevel also offset the opposite way.
    ///
    /// The blurred copy reaches `grow` pixels beyond the source rectangle on
    /// each side, and is moved by `offset`, the distance in whole pixels. A
    /// drop shadow or a gradient glow affects the source rectangle and the
    /// copy:
    ///
    /// ```text
    /// ┌────────────────────────────────┐
    /// │        source rectangle        │
    /// └────────────────────────────────┘
    ///     ┌────────────────────────────────────────────┐
    ///     │       blurred copy, moved by offset        │
    ///     └────────────────────────────────────────────┘
    ///                                   <-offset-><grow>
    ///                                   <----right----->
    /// ```
    ///
    /// Here, `left` is 0, because the copy doesn't reach beyond the left side
    /// of the source rectangle; in general it's `max(0, grow - offset)`.
    ///
    /// A bevel also draws a copy moved by `-offset`, so it grows by the same
    /// amount on opposite sides:
    ///
    /// ```text
    /// <-----left----->
    /// <grow><-offset->
    /// ┌────────────────────────────────────────────┐
    /// │       shadow copy, moved by -offset        │
    /// └────────────────────────────────────────────┘
    ///                 ┌────────────────────────────────┐
    ///                 │        source rectangle        │
    ///                 └────────────────────────────────┘
    ///                     ┌────────────────────────────────────────────┐
    ///                     │      highlight copy, moved by offset       │
    ///                     └────────────────────────────────────────────┘
    ///                                                   <-offset-><grow>
    ///                                                   <----right----->
    /// ```
    fn offset(
        blur_x: Fixed16,
        blur_y: Fixed16,
        passes: u8,
        angle: Fixed16,
        distance: Fixed16,
        bevel: bool,
    ) -> Self {
        let grow_x = glow_growth(blur_x, passes);
        let grow_y = glow_growth(blur_y, passes);
        let (sin, cos) = angle.to_f64().sin_cos();
        let offset_x = pixel_offset(distance.to_f64() * cos);
        let offset_y = pixel_offset(distance.to_f64() * sin);

        if bevel {
            Self::symmetric(grow_x + offset_x.abs(), grow_y + offset_y.abs())
        } else {
            Self {
                left: (grow_x - offset_x).max(0),
                top: (grow_y - offset_y).max(0),
                right: (grow_x + offset_x).max(0),
                bottom: (grow_y + offset_y).max(0),
                clip: false,
            }
        }
    }

    fn with_clip(self, clip: bool) -> Self {
        Self { clip, ..self }
    }
}

/// Returns the area that `filter` affects when it's applied to `source_rect`
/// of a bitmap of the given size, as `BitmapData.generateFilterRect` reports it.
///
/// `source_rect` is in whole pixels. `displacement_map` is the map of a
/// displacement map filter, if it has a valid one.
pub fn generate_filter_rect(
    renderer: &mut dyn RenderBackend,
    width: u32,
    height: u32,
    source_rect: Rectangle<i32>,
    filter: &Filter,
    displacement_map: Option<BitmapData<'_>>,
) -> Rectangle<i32> {
    // Flash Player clips the area of inner filters, and of displacement map
    // filters unless their mode is color, to the bitmap.
    let margins = match filter {
        Filter::BlurFilter(filter) => FilterMargins::symmetric(
            blur_growth(filter.blur_x, filter.num_passes()),
            blur_growth(filter.blur_y, filter.num_passes()),
        ),
        Filter::GlowFilter(filter) => FilterMargins::symmetric(
            glow_growth(filter.blur_x, filter.num_passes()),
            glow_growth(filter.blur_y, filter.num_passes()),
        )
        .with_clip(filter.is_inner()),
        Filter::DropShadowFilter(filter) => FilterMargins::offset(
            filter.blur_x,
            filter.blur_y,
            filter.num_passes(),
            filter.angle,
            filter.distance,
            false,
        )
        .with_clip(filter.is_inner()),
        Filter::GradientGlowFilter(filter) => FilterMargins::offset(
            filter.blur_x,
            filter.blur_y,
            filter.num_passes(),
            filter.angle,
            filter.distance,
            false,
        )
        .with_clip(filter.is_inner()),
        Filter::BevelFilter(filter) => FilterMargins::offset(
            filter.blur_x,
            filter.blur_y,
            filter.num_passes(),
            filter.angle,
            filter.distance,
            true,
        )
        .with_clip(filter.is_inner()),
        Filter::GradientBevelFilter(filter) => FilterMargins::offset(
            filter.blur_x,
            filter.blur_y,
            filter.num_passes(),
            filter.angle,
            filter.distance,
            true,
        )
        .with_clip(filter.is_inner()),
        Filter::ConvolutionFilter(filter) => FilterMargins::symmetric(
            i32::from(filter.num_matrix_cols / 2),
            i32::from(filter.num_matrix_rows / 2),
        ),
        Filter::ColorMatrixFilter(_) => FilterMargins::symmetric(0, 0),
        Filter::DisplacementMapFilter(filter) => {
            let (x, y) = displacement_map.map_or((0, 0), |map| {
                let map = map.read_area(
                    PixelRegion::for_whole_size(map.width(), map.height()),
                    renderer,
                );

                displacement_growth(map.pixels(), filter)
            });

            FilterMargins::symmetric(x, y)
                .with_clip(filter.mode != DisplacementMapFilterMode::Color)
        }
        Filter::ShaderFilter(filter) => {
            // AVM2 calls `generate_shader_filter_rect` directly, because a
            // `ShaderFilter` without a shader can't become a `Filter`.
            return generate_shader_filter_rect(
                width,
                height,
                filter.left_extension,
                filter.top_extension,
                filter.right_extension,
                filter.bottom_extension,
            );
        }
    };

    let source_rect = clip_to_bitmap(source_rect, width, height);
    let rect = Rectangle {
        x_min: source_rect.x_min.wrapping_sub(margins.left),
        x_max: source_rect.x_max.wrapping_add(margins.right),
        y_min: source_rect.y_min.wrapping_sub(margins.top),
        y_max: source_rect.y_max.wrapping_add(margins.bottom),
    };

    if margins.clip {
        clip_to_bitmap(rect, width, height)
    } else {
        rect
    }
}

/// Returns the area that a shader filter with the given extensions affects:
/// the whole bitmap, no matter the source rectangle.
pub fn generate_shader_filter_rect(
    width: u32,
    height: u32,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> Rectangle<i32> {
    Rectangle {
        x_min: left.wrapping_neg(),
        x_max: (width as i32).wrapping_add(right),
        y_min: top.wrapping_neg(),
        y_max: (height as i32).wrapping_add(bottom),
    }
}

/// Clips `rect` to a bitmap of the given size. If they don't overlap, the
/// result is an empty rectangle where Flash Player puts it.
fn clip_to_bitmap(rect: Rectangle<i32>, width: u32, height: u32) -> Rectangle<i32> {
    let rect = Rectangle {
        x_min: rect.x_min.max(0),
        x_max: rect.x_max.min(width as i32),
        y_min: rect.y_min.max(0),
        y_max: rect.y_max.min(height as i32),
    };

    if rect.x_min > rect.x_max || rect.y_min > rect.y_max {
        Rectangle {
            x_min: NO_OVERLAP_POSITION,
            x_max: NO_OVERLAP_POSITION,
            y_min: NO_OVERLAP_POSITION,
            y_max: NO_OVERLAP_POSITION,
        }
    } else {
        rect
    }
}

/// How many pixels a blur filter grows a rectangle by on each side.
fn blur_growth(size: Fixed16, passes: u8) -> i32 {
    ((size.to_f64().max(1.0) * growth_per_size(passes)).round() / 2.0).round() as i32
}

/// How many pixels the blur of a glow, drop shadow, bevel or gradient filter
/// grows a rectangle by on each side. This is rounded differently from the
/// blur filter.
fn glow_growth(size: Fixed16, passes: u8) -> i32 {
    (size.to_f64().max(1.0) * growth_per_size(passes) / 2.0 + 0.5).round_ties_even() as i32
}

fn growth_per_size(passes: u8) -> f64 {
    // Filters from SWF tags can have up to 31 passes, so clamp them like the
    // `quality` setters do.
    f64::from(BLUR_GROWTH_PER_QUALITY[usize::from(passes.min(15))])
}

/// Flash Player moves the offset copy of a drop shadow or bevel by whole
/// pixels after rounding the offset to 1/256 of a pixel. It rounds down,
/// except for offsets of more than 256 pixels to the left or up, which it
/// rounds towards zero.
fn pixel_offset(offset: f64) -> i32 {
    let offset = (offset * 256.0).round() / 256.0;

    if offset < -256.0 {
        offset.trunc() as i32
    } else {
        offset.floor() as i32
    }
}

/// How many pixels a displacement map filter grows a rectangle by on each
/// side, horizontally and vertically: as far as the map can move a pixel,
/// which depends on the value of each component furthest from 128.
fn displacement_growth(map: &[Color], filter: &DisplacementMapFilter) -> (i32, i32) {
    fn channel(component: u32) -> Option<fn(&Color) -> u8> {
        let channel = match DisplacementMapFilterComponent::from_value(component)? {
            DisplacementMapFilterComponent::Red => Color::red,
            DisplacementMapFilterComponent::Green => Color::green,
            DisplacementMapFilterComponent::Blue => Color::blue,
            DisplacementMapFilterComponent::Alpha => Color::alpha,
        };

        Some(channel)
    }

    fn growth(max_deviation: Option<u8>, scale: f32) -> i32 {
        let Some(max_deviation) = max_deviation else {
            return 0;
        };

        if scale.is_nan() {
            return 0;
        }

        let scale = f64::from(scale.abs().min(65535.0));

        (f64::from(max_deviation) * scale / 256.0).floor() as i32
    }

    let channel_x = channel(filter.component_x);
    let channel_y = channel(filter.component_y);
    let mut deviation_x = channel_x.map(|_| 0);
    let mut deviation_y = channel_y.map(|_| 0);

    for color in map {
        let color = color.to_un_multiplied_alpha();

        if let (Some(channel), Some(deviation)) = (channel_x, &mut deviation_x) {
            *deviation = (*deviation).max(channel(&color).abs_diff(128));
        }

        if let (Some(channel), Some(deviation)) = (channel_y, &mut deviation_y) {
            *deviation = (*deviation).max(channel(&color).abs_diff(128));
        }
    }

    (
        growth(deviation_x, filter.scale_x),
        growth(deviation_y, filter.scale_y),
    )
}

pub fn apply_filter<'gc>(
    context: &mut UpdateContext<'gc>,
    target: BitmapData<'gc>,
    source: BitmapData<'gc>,
    source_point: (u32, u32),
    source_size: (u32, u32),
    dest_point: (i32, i32),
    filter: Filter,
) {
    // Prevent creating 0x0 textures.
    // FIXME: this is not correct.
    // Currently at minimum, applyFilter(blur) is bugged in that
    // it doesn't include the blur's dimensions (see calculate_dest_rect).
    // In other words, blur with 0x0 source rect is not supposed to be a noop.
    // Once it is fixed, this check should be removed or replaced by
    // "if after including size adjustment the size is still 0, return".
    if source_size.0 == 0 || source_size.1 == 0 {
        return;
    }

    if !context.renderer.is_filter_supported(&filter) {
        let mut source_region = PixelRegion::for_whole_size(source.width(), source.height());
        let mut dest_region = PixelRegion::for_whole_size(target.width(), target.height());
        dest_region.clamp_with_intersection(
            dest_point,
            (source_point.0 as i32, source_point.1 as i32),
            (source_size.0 as i32, source_size.1 as i32),
            &mut source_region,
        );

        if dest_region.width() == 0 || dest_region.height() == 0 {
            return;
        }

        // Until we support these filters, treat this like a copy
        copy_on_cpu(
            context.gc(),
            context.renderer,
            source,
            target,
            source_region,
            dest_region,
            false,
        );
        return;
    }

    let source_handle = source.bitmap_handle(context.gc(), context.renderer);
    let (target, _) = target.overwrite_cpu_pixels_from_gpu(context.gc());
    let mut write = target.borrow_mut(context.gc());
    let dest = write.bitmap_handle(context.renderer);

    let sync_handle = context.renderer.apply_filter(
        source_handle,
        source_point,
        source_size,
        dest,
        dest_point,
        filter,
    );
    let region = PixelRegion::for_whole_size(write.width(), write.height());
    match sync_handle {
        Some(sync_handle) => write.set_gpu_dirty(context.gc(), sync_handle, region),
        None => {
            tracing::warn!("BitmapData.apply_filter: Renderer not yet implemented")
        }
    }
}

fn copy_on_cpu<'gc>(
    context: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    source: BitmapData<'gc>,
    dest: BitmapData<'gc>,
    source_region: PixelRegion,
    dest_region: PixelRegion,
    blend: bool,
) {
    copy_on_cpu::copy_on_cpu(
        context,
        renderer,
        source,
        dest,
        source_region,
        dest_region,
        blend,
    );
}

fn blend_and_transform<'gc>(
    context: &mut UpdateContext<'gc>,
    source: BitmapData<'gc>,
    dest: BitmapData<'gc>,
    source_region: PixelRegion,
    dest_region: PixelRegion,
    transform: &ColorTransform,
) {
    let dest_is_source = source.ptr_eq(dest);
    let mut dest = dest.sync(context.renderer).borrow_mut(context.gc());

    if dest_is_source {
        for y in 0..dest_region.height() {
            for x in 0..dest_region.width() {
                let mut color =
                    dest.get_pixel32_raw(source_region.x_min + x, source_region.y_min + y);
                color = Color::from(transform * swf::Color::from(color.to_un_multiplied_alpha()))
                    .to_premultiplied_alpha(true);
                color = dest
                    .get_pixel32_raw(dest_region.x_min + x, dest_region.y_min + y)
                    .blend_over(&color);
                if !dest.transparency() {
                    color = color.with_alpha(255);
                }
                dest.set_pixel32_raw(dest_region.x_min + x, dest_region.y_min + y, color);
            }
        }
    } else {
        let source = source.read_area(source_region, context.renderer);
        let opaque = !dest.transparency();

        for y in 0..dest_region.height() {
            for x in 0..dest_region.width() {
                let mut color =
                    source.get_pixel32_raw(source_region.x_min + x, source_region.y_min + y);
                color = Color::from(transform * swf::Color::from(color.to_un_multiplied_alpha()))
                    .to_premultiplied_alpha(true);
                color = dest
                    .get_pixel32_raw(dest_region.x_min + x, dest_region.y_min + y)
                    .blend_over(&color);
                if opaque {
                    color = color.with_alpha(255);
                }
                dest.set_pixel32_raw(dest_region.x_min + x, dest_region.y_min + y, color);
            }
        }
    }

    dest.set_cpu_dirty(context.gc(), dest_region);
}

#[expect(clippy::too_many_arguments)]
pub fn draw<'gc>(
    context: &mut UpdateContext<'gc>,
    target: BitmapData<'gc>,
    mut source: IBitmapDrawable<'gc>,
    transform: Transform,
    smoothing: bool,
    blend_mode: BlendMode,
    clip_rect: Option<Rectangle<Twips>>,
    quality: StageQuality,
) -> Result<(), BitmapDataDrawError> {
    // Calculate the maximum potential area that this draw call will affect
    let bounds = transform.matrix * source.bounds();
    let mut dirty_region = PixelRegion::from(bounds);
    dirty_region.clamp(target.width(), target.height());
    if dirty_region.width() == 0 || dirty_region.height() == 0 {
        return Ok(());
    }

    // This can be a simple and efficient blit as long as:
    // - We are using a bitmapdata as a source
    // - We aren't using impactful blend modes
    // - We don't have a scale component of the transform matrix
    if let IBitmapDrawable::BitmapData(source) = &source {
        // This seems to do nothing in Flash, regardless of the pixel contents
        // of the source BitmapData. Note - this is different from drawing a 'Bitmap'
        // with the same underlying 'BitmapData'
        if blend_mode == BlendMode::Alpha || blend_mode == BlendMode::Erase {
            return Ok(());
        }

        if (blend_mode == BlendMode::Normal || blend_mode == BlendMode::Layer)
            && transform.matrix.a == 1.0
            && transform.matrix.b == 0.0
            && transform.matrix.c == 0.0
            && transform.matrix.d == 1.0
        {
            let mut source_region = PixelRegion::for_whole_size(source.width(), source.height());
            let mut dest_region = PixelRegion::for_whole_size(target.width(), target.height());
            let tx = transform.matrix.tx.to_pixels().floor() as i32;
            let ty = transform.matrix.ty.to_pixels().floor() as i32;

            let (cx, cy, cw, ch) = if let Some(clip_rect) = &clip_rect {
                (
                    clip_rect.x_min.to_pixels().floor() as i32,
                    clip_rect.y_min.to_pixels().floor() as i32,
                    clip_rect.width().to_pixels().ceil() as i32,
                    clip_rect.height().to_pixels().ceil() as i32,
                )
            } else {
                (0, 0, target.width() as i32, target.height() as i32)
            };

            dest_region.clamp_with_intersection(
                (cx, cy),
                (cx - tx, cy - ty),
                (cw, ch),
                &mut source_region,
            );

            let source_is_cpu = source.can_read(source_region);
            let dest_is_cpu =
                target.can_read(PixelRegion::for_whole_size(target.width(), target.height()));

            // Now that we know which area of pixels is going to change...
            // If that area exists on the CPU, perform the equivalent operation locally to avoid potential future readbacks
            // Otherwise, continue as normal and do a full GPU draw
            // (blend_and_transform and copy_on_cpu are 100% identical to a GPU draw under the conditions checked above)
            if source_is_cpu && dest_is_cpu {
                if transform.color_transform != ColorTransform::default() {
                    blend_and_transform(
                        context,
                        *source,
                        target,
                        source_region,
                        dest_region,
                        &transform.color_transform,
                    );
                } else {
                    copy_on_cpu(
                        context.gc(),
                        context.renderer,
                        *source,
                        target,
                        source_region,
                        dest_region,
                        source.transparency(), // If transparent source, blend the pixels. Otherwise they'll be 0xFF alpha and nothing to blend.
                    );
                }
                return Ok(());
            }
        }
    }

    let mut transform_stack = ruffle_render::transform::TransformStack::new();
    transform_stack.push(&transform);

    let mut cache_draws = vec![];
    let mut render_context = RenderContext {
        renderer: context.renderer,
        commands: CommandList::new(),
        cache_draws: &mut cache_draws,
        gc_context: context.gc_context,
        library: context.library,
        ui: context.ui,
        transform_stack: &mut transform_stack,
        is_offscreen: true,
        use_bitmap_cache: false,
        stage: context.stage,
        player_runtime: context.avm2.player_runtime,
    };

    // Make the screen opacity match the opacity of this bitmap

    let clip_mat = clip_rect.map(|clip_rect| {
        // Note - we do *not* apply the matrix to the clip rect,
        // to match Flash's behavior.
        let clip_mat = Matrix {
            a: (clip_rect.x_max - clip_rect.x_min).to_pixels() as f32,
            b: 0.0,
            c: 0.0,
            d: (clip_rect.y_max - clip_rect.y_min).to_pixels() as f32,
            tx: clip_rect.x_min,
            ty: clip_rect.y_min,
        };

        render_context.commands.push_mask();
        // The color doesn't matter, as this is a mask.
        render_context
            .commands
            .draw_rect(swf::Color::BLACK, clip_mat);
        render_context.commands.activate_mask();

        clip_mat
    });

    match &mut source {
        IBitmapDrawable::BitmapData(data) => {
            data.render(smoothing, &mut render_context, PixelSnapping::Never);
        }
        IBitmapDrawable::DisplayObject(object) => {
            let options = RenderOptions {
                apply_transform: false,
                ..Default::default()
            };
            object.render_with_options(&mut render_context, options);
        }
    }

    if let Some(clip_mat) = clip_mat {
        // Draw the rectangle again after deactivating the mask,
        // to reset the stencil buffer.
        render_context.commands.deactivate_mask();
        render_context
            .commands
            .draw_rect(swf::Color::BLACK, clip_mat);
        render_context.commands.pop_mask();
    }

    let handle = target.bitmap_handle(render_context.gc(), render_context.renderer);

    let commands = if blend_mode == BlendMode::Normal {
        render_context.commands
    } else {
        let mut commands = CommandList::new();
        commands.blend(
            render_context.commands,
            RenderBlendMode::Builtin(blend_mode),
        );
        commands
    };

    let (target, include_dirty_area) = target.overwrite_cpu_pixels_from_gpu(context.gc());
    let mut write = target.borrow_mut(context.gc());
    // If we have another dirty area to preserve, expand this to include it
    if let Some(old) = include_dirty_area {
        dirty_region.union(old);
    }

    assert!(
        cache_draws.is_empty(),
        "BitmapData.draw() should not use cacheAsBitmap"
    );
    let image = context
        .renderer
        .render_offscreen(handle, commands, quality, dirty_region);

    match image {
        Some(sync_handle) => {
            write.set_gpu_dirty(context.gc(), sync_handle, dirty_region);
            Ok(())
        }
        None => Err(BitmapDataDrawError::Unimplemented),
    }
}

pub fn get_vector<'gc>(
    target: BitmapData,
    renderer: &mut dyn RenderBackend,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> Vec<Avm2Value<'gc>> {
    let mut region = PixelRegion::for_region_i32(x, y, width, height);
    region.clamp(target.width(), target.height());

    let mut result = Vec::with_capacity((region.width() * region.height()) as usize);

    let read = target.read_area(region, renderer);

    for y in region.y_min..region.y_max {
        for x in region.x_min..region.x_max {
            let color = read.get_pixel32_raw(x, y);
            let color = u32::from(color.to_un_multiplied_alpha());
            result.push(color.into());
        }
    }

    result
}

pub fn set_vector<'gc>(
    activation: &mut Activation<'_, 'gc>,
    target: BitmapData<'gc>,
    x_min: u32,
    y_min: u32,
    x_max: u32,
    y_max: u32,
    vector: &VectorStorage<'gc>,
) -> Result<(), Error<'gc>> {
    // If the vector doesn't contain enough data, no change happens and error immediately.
    let width = (x_max - x_min) as usize;
    let height = (y_max - y_min) as usize;
    if vector.length() < width * height {
        return Err(make_error_2006(activation, Error2006Type::RangeError));
    }

    let region = PixelRegion::for_region(x_min, y_min, width as u32, height as u32);

    let bitmap_data = target.sync(activation.context.renderer);
    let mut bitmap_data = bitmap_data.borrow_mut(activation.gc());
    let transparency = bitmap_data.transparency();
    let mut iter = vector.iter();
    bitmap_data.set_cpu_dirty(activation.gc(), region);
    for y in region.y_min..region.y_max {
        for x in region.x_min..region.x_max {
            let color = iter
                .next()
                .expect("BitmapData.setVector: Expected element")
                .as_u32();

            bitmap_data.set_pixel32_raw(
                x,
                y,
                Color::from(color).to_premultiplied_alpha(transparency),
            );
        }
    }
    Ok(())
}

pub fn get_pixels_as_byte_array<'gc>(
    activation: &mut Activation<'_, 'gc>,
    target: BitmapData,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    result: &mut ByteArrayStorage,
) -> Result<(), Error<'gc>> {
    let mut region = PixelRegion::for_region_i32(x, y, width, height);
    region.clamp(target.width(), target.height());

    let read = target.read_area(region, activation.context.renderer);
    for y in region.y_min..region.y_max {
        for x in region.x_min..region.x_max {
            let color = read.get_pixel32_raw(x, y);
            result
                .write_unsigned_int(color.to_un_multiplied_alpha().into())
                .map_err(|e| e.to_avm(activation))?;
        }
    }

    Ok(())
}

#[expect(clippy::too_many_arguments)]
pub fn set_pixels_from_byte_array<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    bytearray: &mut ByteArrayStorage,
) -> Result<(), ByteArrayError> {
    let mut region = PixelRegion::for_region_i32(x, y, width, height);
    region.clamp(target.width(), target.height());
    let transparency = target.transparency();

    let target = if region.width() == target.width() && region.height() == target.height() {
        // If we're filling the whole region, we can discard the gpu data
        target.overwrite_cpu_pixels_from_gpu(mc).0
    } else {
        // If we're filling a partial region, finish any gpu->cpu sync
        target.sync(renderer)
    };
    let mut write = target.borrow_mut(mc);

    if region.width() > 0 && region.height() > 0 {
        for y in region.y_min..region.y_max {
            for x in region.x_min..region.x_max {
                // Copy data from bytearray until EOFError or finished
                let color = bytearray.read_unsigned_int()?;
                write.set_pixel32_raw(
                    x,
                    y,
                    Color::from(color).to_premultiplied_alpha(transparency),
                );
            }
        }

        write.set_cpu_dirty(mc, region)
    }

    Ok(())
}

#[expect(clippy::too_many_arguments)]
pub fn pixel_dissolve<'gc>(
    mc: &Mutation<'gc>,
    renderer: &mut dyn RenderBackend,
    target: BitmapData<'gc>,
    source_bitmap: BitmapData<'gc>,
    src_rect: (i32, i32, i32, i32),
    dest_point: (i32, i32),
    random_seed: i32,
    num_pixels: i32,
    fill_color: u32,
) -> i32 {
    /// Returns at least 2. Always returns an even number.
    fn get_feistel_block_size(sequence_length: u32) -> u32 {
        let sequence_length = sequence_length.max(2);

        // For the given sequence length, figure out the number of bits required to
        // represent all indices for the sequence. After that, round up to
        // the nearest even number of bits.
        // For instance, for a sequence of length 9, 4 bits are required,
        // and 4 is even, so the result is 4.
        // For a sequence of length 8, 3 bits are required, but 3 is not
        // even, so round up to 4.

        let mut bit_number: u32 = 0;
        let mut num = sequence_length - 1;

        while num > 0 {
            num /= 2;
            bit_number += 1;
        }

        bit_number + (bit_number % 2)
    }

    /// Meant to be a bijective function that takes a raw index and gives the corresponding
    /// Feistel index.
    ///
    /// # Arguments
    ///
    /// * `raw_permutation_index` - Must obey '0 <= permutation_raw_index < permutation_length`.
    /// * `feistel_block_size` - See `get_feistel_block_size()`.
    fn pixel_dissolve_raw_to_feistel_index(
        raw_permutation_index: u32,
        feistel_block_size: u32,
    ) -> u32 {
        // Discussion on Feistel networks:
        // https://github.com/ruffle-rs/ruffle/issues/10962

        // For the simple balanced variant of a Feistel network, an even number of
        // bits for the block size is required (unbalanced Feistel networks
        // also exists, but are presumably more complex).

        // Applying a single round of Feistel.

        let feistel_halfpiece_size = feistel_block_size / 2;

        let halfpiece1 = raw_permutation_index >> feistel_halfpiece_size;
        let halfpiece2 = raw_permutation_index & ((1 << feistel_halfpiece_size) - 1);

        // Apply some function to make the output appear more random.
        // TODO: It would be good to test and improve this heuristic function for creating
        //   random-looking output. One possibility is some decent but fast PRNG. The function can
        //   also take `feistel_block_size` as an argument.
        // This specific function was gotten by trial-and-error on what might make the output look
        // random.
        fn f(num: u32) -> u32 {
            num * num + 1
        }
        let result_before_xor = (f(halfpiece2)) % (1 << feistel_halfpiece_size);

        let new_halfpiece1 = halfpiece2;
        let new_halfpiece2 = halfpiece1 ^ result_before_xor;

        (new_halfpiece2 << feistel_halfpiece_size) | new_halfpiece1
    }

    fn write_pixel(
        write: &mut RefMut<'_, BitmapRawData>,
        different_source_than_target: &Option<Ref<'_, BitmapRawData>>,
        fill_color: u32,
        transparency: bool,
        base_point: (u32, u32),
        read_offset: (u32, u32),
        write_offset: (u32, u32),
    ) {
        let read_point = (read_offset.0 + base_point.0, read_offset.1 + base_point.1);
        let write_point = (write_offset.0 + base_point.0, write_offset.1 + base_point.1);

        match different_source_than_target {
            None => {
                write.set_pixel32_raw(
                    write_point.0,
                    write_point.1,
                    Color::from(fill_color).to_premultiplied_alpha(transparency),
                );
            }
            Some(different_source) => {
                write.set_pixel32_raw(
                    write_point.0,
                    write_point.1,
                    different_source.get_pixel32_raw(read_point.0, read_point.1),
                );
            }
        }
    }

    // Apparently,
    // "numPixels:int (default = 0) — The default is 1/30 of the source area (width x height). "
    // is wrong.

    // Extract points and areas.

    let (src_min_x, src_min_y, src_width, src_height) = src_rect;

    let src_width = src_width.max(0);
    let src_height = src_height.max(0);

    if src_width == 0 || src_height == 0 {
        return 0;
    }

    let (dest_min_x, dest_min_y) = dest_point;

    let transparency = target.transparency();

    let mut source_region =
        PixelRegion::for_whole_size(source_bitmap.width(), source_bitmap.height());
    let mut dest_region = PixelRegion::for_whole_size(target.width(), target.height());
    dest_region.clamp_with_intersection(
        (dest_min_x, dest_min_y),
        (src_min_x, src_min_y),
        (src_width, src_height),
        &mut source_region,
    );

    if dest_region.width() == 0 || dest_region.height() == 0 {
        return 0;
    }

    let write_offset = (dest_region.x_min, dest_region.y_min);
    let read_offset = (source_region.x_min, source_region.y_min);

    let different_source_than_target = if source_bitmap.ptr_eq(target) {
        None
    } else {
        Some(source_bitmap.read_area(source_region, renderer))
    };

    let final_pixel_sequence_length = dest_region.width() * dest_region.height();

    let num_pixels = num_pixels.min(final_pixel_sequence_length as i32);

    let target = target.sync(renderer);
    let mut write = target.borrow_mut(mc);

    // For compliance with the official Flash Player, we always write the pixel at (0, 0).
    write_pixel(
        &mut write,
        &different_source_than_target,
        fill_color,
        transparency,
        (0, 0),
        read_offset,
        write_offset,
    );

    let feistel_block_size: u32 = get_feistel_block_size(final_pixel_sequence_length);
    let permutation_length = 1 << feistel_block_size;
    // Raw permutation index.
    let mut raw_perm_index = (random_seed % (permutation_length as i32)) as u32;

    for _ in 0..num_pixels {
        // Feistel permutation index.
        let mut feistel_perm_index = 0;

        // Safety mechanism, in case there is a bug in the implementation.
        let mut loop_counter = 0;

        // Find a valid index to write to.
        // Since the pixel at (0, 0) is always written, we always skip `feistel_perm_index == 0`.
        while (feistel_perm_index == 0 || feistel_perm_index >= final_pixel_sequence_length)
            && final_pixel_sequence_length != 1
        {
            raw_perm_index = (raw_perm_index + 1) % permutation_length;

            feistel_perm_index =
                pixel_dissolve_raw_to_feistel_index(raw_perm_index, feistel_block_size);

            loop_counter += 1;

            if loop_counter > permutation_length + 2 {
                // Should never occur, but inserted as a safety mechanism, and the worst possible
                // issue from this is lack of writing all pixels as well as potentially
                // poorer performance.
                break;
            }
        }

        let base_point = (
            feistel_perm_index % dest_region.width(),
            feistel_perm_index / dest_region.width(),
        );

        write_pixel(
            &mut write,
            &different_source_than_target,
            fill_color,
            transparency,
            base_point,
            read_offset,
            write_offset,
        );
    }

    write.set_cpu_dirty(mc, dest_region);

    raw_perm_index as i32
}

pub enum EncodeOptions {
    Jpeg { quality: u8 },
    Png { fast_compression: bool },
}

pub fn encode(
    bitmap: BitmapData,
    renderer: &mut dyn RenderBackend,
    region: PixelRegion,
    options: EncodeOptions,
    bytearray: &mut ByteArrayStorage,
) -> Result<(), ImageError> {
    let read = bitmap.read_area(region, renderer);

    let pixels: Vec<_> = (region.y_min..region.y_max)
        .flat_map(|y| (region.x_min..region.x_max).map(move |x| (x, y)))
        .map(|(x, y)| read.get_pixel32_raw(x, y))
        .collect();

    match options {
        EncodeOptions::Jpeg { quality } => {
            // Flash encodes the premultiplied color, i.e. as if composited onto black.
            let rgb_data: Vec<u8> = pixels
                .iter()
                .flat_map(|color| [color.red(), color.green(), color.blue()])
                .collect();

            let encoder = JpegEncoder::new_with_quality(bytearray, quality);

            encoder.write_image(
                &rgb_data,
                region.width(),
                region.height(),
                ExtendedColorType::Rgb8,
            )?;
        }
        EncodeOptions::Png { fast_compression } => {
            // Flash only writes an alpha channel if the encoded area has a non-opaque pixel.
            let has_alpha = pixels.iter().any(|color| color.alpha() != 255);
            let pixels = pixels.iter().map(|color| color.to_un_multiplied_alpha());

            let (data, color_type): (Vec<u8>, _) = if has_alpha {
                let data = pixels
                    .flat_map(|color| [color.red(), color.green(), color.blue(), color.alpha()])
                    .collect();
                (data, ExtendedColorType::Rgba8)
            } else {
                let data = pixels
                    .flat_map(|color| [color.red(), color.green(), color.blue()])
                    .collect();
                (data, ExtendedColorType::Rgb8)
            };

            let compression = if fast_compression {
                CompressionType::Fast
            } else {
                CompressionType::Default
            };

            let encoder =
                PngEncoder::new_with_quality(bytearray, compression, FilterType::Adaptive);

            encoder.write_image(&data, region.width(), region.height(), color_type)?;
        }
    };

    Ok(())
}
