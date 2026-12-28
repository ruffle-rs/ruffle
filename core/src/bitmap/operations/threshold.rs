use crate::bitmap::bitmap_data::{BitmapData, Color, ThresholdOperation};
use gc_arena::Mutation;
use ruffle_render::backend::RenderBackend;
use ruffle_render::bitmap::PixelRegion;
use std::cell::Cell;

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
    color: u32,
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
    let color = Color::from(color).to_premultiplied_alpha(true);

    let width = dest_region.width() as usize;
    let dest_stride = write.width();
    let source_stride = source.as_ref().map_or(dest_stride, |source| source.width());
    let pixels = Cell::from_mut(write.raw_pixels_mut().as_mut_slice()).as_slice_of_cells();

    // Check each pixel
    for y in 0..dest_region.height() {
        let dest_y = dest_region.y_min + y;
        let dest_start = (dest_region.x_min + dest_y * dest_stride) as usize;
        let source_y = source_region.y_min + y;
        let source_start = (source_region.x_min + source_y * source_stride) as usize;

        // Extract source color
        // If the test fails, but copy_source is true then take the color from the source
        // [NA] Spot the bug? We don't set the alpha to 0xFF for opaque BMDs. Yay flash.
        let count = if let Some(source) = &source {
            let source = &source.raw_pixels()[source_start..][..width];
            let row = source.iter().zip(&pixels[dest_start..][..width]);
            let row =
                row.map(|(&src, dest)| (src, if copy_source { src } else { dest.get() }, dest));
            threshold_row(row, operation, masked_threshold, color, mask)
        } else if in_place {
            // The branch below would give the same result, but it's only vectorized when
            // the rows don't overlap. Here, each pixel only depends on itself.
            let row = pixels[dest_start..][..width].iter();
            let row = row.map(|pixel| (pixel.get(), pixel.get(), pixel));
            threshold_row(row, operation, masked_threshold, color, mask)
        } else {
            // The regions can overlap, so a pixel that was just set can be read again
            let source = &pixels[source_start..][..width];
            let row = source.iter().zip(&pixels[dest_start..][..width]);
            let row = row.map(|(src, dest)| {
                let src = src.get();
                (src, if copy_source { src } else { dest.get() }, dest)
            });
            threshold_row(row, operation, masked_threshold, color, mask)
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

/// Sets a row of pixels for `threshold`, and returns how many of them passed the test.
///
/// Each item is the color to test, the color to use if the test fails, and the pixel to set.
fn threshold_row<'a>(
    row: impl Iterator<Item = (Color, Color, &'a Cell<Color>)>,
    operation: ThresholdOperation,
    masked_threshold: u32,
    color: Color,
    mask: u32,
) -> u32 {
    fn set_pixels<'a>(
        row: impl Iterator<Item = (Color, Color, &'a Cell<Color>)>,
        color: Color,
        test: impl Fn(u32) -> bool,
    ) -> u32 {
        let mut modified_count = 0;
        for (source_color, other_color, dest) in row {
            // If the test, as defined by the operation pass then set to input color
            let passed = test(source_color.into());
            modified_count += u32::from(passed);
            dest.set(if passed { color } else { other_color });
        }
        modified_count
    }

    // Picking the comparison outside of the loop allows the loop to be vectorized.
    let t = masked_threshold;
    match operation {
        ThresholdOperation::Equals => set_pixels(row, color, |v| v & mask == t),
        ThresholdOperation::NotEquals => set_pixels(row, color, |v| v & mask != t),
        ThresholdOperation::LessThan => set_pixels(row, color, |v| v & mask < t),
        ThresholdOperation::LessThanOrEquals => set_pixels(row, color, |v| v & mask <= t),
        ThresholdOperation::GreaterThan => set_pixels(row, color, |v| v & mask > t),
        ThresholdOperation::GreaterThanOrEquals => set_pixels(row, color, |v| v & mask >= t),
    }
}
