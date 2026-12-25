//! 9-slice scaling, as set by `scale9Grid` or the `DefineScalingGrid` tag.

use crate::matrix::Matrix;
use swf::{Rectangle, Twips};

/// Whether the matrix neither rotates, skews nor flips.
pub fn accepts_matrix(matrix: &Matrix) -> bool {
    // The largest skew at which Flash Player still accepts a scale9 grid.
    const MAX_SKEW: f32 = 1.0 / 4096.0;

    matrix.a > 0.0 && matrix.d > 0.0 && matrix.b.abs() <= MAX_SKEW && matrix.c.abs() <= MAX_SKEW
}

/// Whether the grid lies strictly inside the bounds on both axes.
pub fn accepts_grid(bounds: &Rectangle<Twips>, grid: &Rectangle<Twips>) -> bool {
    // These distances wrap in Flash Player, so a far enough edge counts as on the other side.
    let has_margin = |from: Twips, to: Twips| to.get().wrapping_sub(from.get()) > 0;

    let strictly_inside = |bounds_min, grid_min, grid_max, bounds_max| {
        grid_min < grid_max && has_margin(bounds_min, grid_min) && has_margin(grid_max, bounds_max)
    };

    bounds.is_valid()
        && strictly_inside(bounds.x_min, grid.x_min, grid.x_max, bounds.x_max)
        && strictly_inside(bounds.y_min, grid.y_min, grid.y_max, bounds.y_max)
}
