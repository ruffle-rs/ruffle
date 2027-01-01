//! 9-slice scaling, as set by `scale9Grid` or the `DefineScalingGrid` tag.

use crate::matrix::{Matrix, round_to_i32};
use crate::shape_utils::{DistilledShape, DrawCommand, DrawPath};
use std::borrow::Cow;
use swf::{FillStyle, Fixed16, LineStyle, Point, Rectangle, Twips};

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

/// Slices a shape by moving its points, without splitting any edge at a grid line.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Scale9 {
    /// From the gridded object's own space to sliced space, which is scaled but not positioned.
    x: Axis,
    y: Axis,
    /// The matrix of a shape child sliced by its parent's grid; identity otherwise.
    child_matrix: Matrix,
    /// From sliced space back to the space of the shape being sliced, ignoring position.
    sliced_to_local: Matrix,
}

impl Scale9 {
    /// Returns `None` where Flash Player draws the object plainly scaled.
    pub fn new(bounds: Rectangle<Twips>, grid: Rectangle<Twips>, matrix: Matrix) -> Option<Self> {
        if !accepts_matrix(&matrix) || !accepts_grid(&bounds, &grid) {
            return None;
        }

        let sliced_to_local = inverse_without_position(matrix)?;

        Some(Self {
            x: Axis::new(
                (bounds.x_min, bounds.x_max),
                (grid.x_min, grid.x_max),
                matrix.a,
                matrix.tx,
            ),
            y: Axis::new(
                (bounds.y_min, bounds.y_max),
                (grid.y_min, grid.y_max),
                matrix.d,
                matrix.ty,
            ),
            child_matrix: Matrix::IDENTITY,
            sliced_to_local,
        })
    }

    /// The same slicing for a shape child of the gridded object.
    pub fn for_child(self, child_matrix: Matrix) -> Option<Self> {
        let parent_scale = self.sliced_to_local.inverse()?;
        // Taken out of the bands, as inverting it with the matrix would scale up its rounding.
        let position = parent_scale * Point::new(child_matrix.tx, child_matrix.ty);

        Some(Self {
            x: self.x.without_position(position.x),
            y: self.y.without_position(position.y),
            child_matrix,
            sliced_to_local: inverse_without_position(child_matrix)? * self.sliced_to_local,
        })
    }

    /// Takes what slicing already applied to the points back out of the render matrix.
    pub fn sliced_to_local(&self) -> Matrix {
        self.sliced_to_local
    }

    /// Strokes scale only by a child's own matrix.
    pub fn stroke_scale(&self) -> f32 {
        self.child_matrix.line_scale()
    }

    /// Moves the shape's paths to sliced space.
    pub fn slice<'a>(&self, mut shape: DistilledShape<'a>) -> DistilledShape<'a> {
        shape.paths.retain_mut(|path| {
            match path {
                DrawPath::Fill {
                    style, commands, ..
                } => {
                    let fill_transform = self.slice_commands(commands);
                    transform_fill(style.to_mut(), fill_transform);
                }
                DrawPath::Stroke {
                    style, commands, ..
                } => {
                    let fill_transform = self.slice_commands(commands);

                    // Flash Player doesn't draw a sliced line that is just a dot.
                    if is_dot(commands) {
                        return false;
                    }

                    let mut fill = style.fill_style().clone();
                    transform_fill(&mut fill, fill_transform);

                    let width = style.width().get() as f32 * self.stroke_scale();
                    let sliced = LineStyle::clone(style)
                        .with_fill_style(fill)
                        .with_width(Twips::new(round_to_i32(width)));

                    *style = Cow::Owned(sliced);
                }
            }

            true
        });

        shape
    }

    /// Returns the matrix that moves the path's gradient or bitmap to match.
    fn slice_commands(&self, commands: &mut [DrawCommand]) -> Matrix {
        if self.child_matrix != Matrix::IDENTITY {
            for_each_point(commands, |p| self.child_matrix * p);
        }

        let unsliced_bounds = anchor_bounds(commands);

        // TODO: Flash Player slices cubic curves differently from moving their control points.
        for_each_point(commands, |p| Point::new(self.x.map(p.x), self.y.map(p.y)));

        // A gradient or bitmap is refitted to the path as a whole, not band by band.
        // TODO: This fits each path on its own anchor points, and a stroke like a fill,
        // which places gradients slightly off from Flash Player, in strokes more than in fills.
        fit_rectangle(unsliced_bounds, anchor_bounds(commands)) * self.child_matrix
    }
}

fn inverse_without_position(matrix: Matrix) -> Option<Matrix> {
    Matrix {
        tx: Twips::ZERO,
        ty: Twips::ZERO,
        ..matrix
    }
    .inverse()
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct Axis {
    grid: (Twips, Twips),
    bands: [Span; 3],
}

impl Axis {
    fn new(bounds: (Twips, Twips), grid: (Twips, Twips), scale: f32, translate: Twips) -> Self {
        // In i64, so that bounds spanning the whole twip range can't overflow.
        let [bounds_min, bounds_max, grid_min, grid_max] =
            [bounds.0, bounds.1, grid.0, grid.1].map(|t| i64::from(t.get()));
        let first_corner = grid_min - bounds_min;
        let last_corner = bounds_max - grid_max;

        // The position is taken back out below, but decides which way half twips round.
        let place =
            |edge: i64| i64::from(round_to_i32(edge as f32 * scale)) + i64::from(translate.get());

        let placed_min = place(bounds_min);
        let placed_max = place(bounds_max);

        let (drawn_first, drawn_last) =
            fit_corners(first_corner, last_corner, placed_max - placed_min);

        let inner_min = placed_min + drawn_first;
        let inner_max = placed_max - drawn_last;

        let axis = Self {
            grid,
            bands: [
                Span::fit((bounds_min, grid_min), (placed_min, inner_min)),
                Span::fit((grid_min, grid_max), (inner_min, inner_max)),
                Span::fit((grid_max, bounds_max), (inner_max, placed_max)),
            ],
        };

        axis.without_position(translate)
    }

    fn without_position(mut self, position: Twips) -> Self {
        for band in &mut self.bands {
            // Wrapping, like twips do, so that no position can make this overflow.
            band.offset = band.offset.wrapping_sub(position.get());
        }

        self
    }

    /// A point on a grid line goes with the corner.
    fn map(&self, p: Twips) -> Twips {
        let band = if p <= self.grid.0 {
            0
        } else if p < self.grid.1 {
            1
        } else {
            2
        };

        self.bands[band].map(p)
    }
}

/// The sizes two corners are drawn at: their own, or both shrunk if they don't fit in `size`.
fn fit_corners(first: i64, last: i64, size: i64) -> (i64, i64) {
    if first + last < size {
        return (first, last);
    }

    // Flash Player divides by one more than both corners, in 16.16 fixed point.
    const FIXED_ONE: i64 = Fixed16::ONE.get() as i64;

    let divide_half_up = |n: i64, d: i64| (2 * n + d) / (2 * d);

    let factor = divide_half_up(size * FIXED_ONE, first + last + 1);
    let shrink = |corner: i64| divide_half_up(corner * factor, FIXED_ONE);

    (shrink(first), shrink(last))
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct Span {
    scale: f32,
    offset: i32,
}

impl Span {
    fn fit(from: (i64, i64), to: (i64, i64)) -> Self {
        // An empty span can only be moved, not scaled.
        if from.0 == from.1 {
            return Self {
                scale: 1.0,
                offset: (to.0 - from.0) as i32,
            };
        }

        let scale = (to.1 - to.0) as f32 / (from.1 - from.0) as f32;

        Self {
            scale,
            offset: round_to_i32(to.0 as f32 - from.0 as f32 * scale),
        }
    }

    fn map(self, p: Twips) -> Twips {
        Twips::new(round_to_i32(p.get() as f32 * self.scale).wrapping_add(self.offset))
    }
}

fn fit_rectangle(from: Rectangle<Twips>, to: Rectangle<Twips>) -> Matrix {
    let span = |from: (Twips, Twips), to: (Twips, Twips)| {
        Span::fit(
            (from.0.get().into(), from.1.get().into()),
            (to.0.get().into(), to.1.get().into()),
        )
    };

    let x = span((from.x_min, from.x_max), (to.x_min, to.x_max));
    let y = span((from.y_min, from.y_max), (to.y_min, to.y_max));

    Matrix::create_box(x.scale, y.scale, Twips::new(x.offset), Twips::new(y.offset))
}

fn transform_fill(style: &mut FillStyle, transform: Matrix) {
    let matrix = match style {
        FillStyle::Color(_) => return,
        FillStyle::LinearGradient(gradient)
        | FillStyle::RadialGradient(gradient)
        | FillStyle::FocalGradient { gradient, .. } => &mut gradient.matrix,
        FillStyle::Bitmap { matrix, .. } => matrix,
    };

    *matrix = (transform * Matrix::from(*matrix)).into();
}

fn for_each_point(commands: &mut [DrawCommand], f: impl Fn(Point<Twips>) -> Point<Twips>) {
    for command in commands {
        match command {
            DrawCommand::MoveTo(point) | DrawCommand::LineTo(point) => *point = f(*point),
            DrawCommand::QuadraticCurveTo { control, anchor } => {
                *control = f(*control);
                *anchor = f(*anchor);
            }
            DrawCommand::CubicCurveTo {
                control_a,
                control_b,
                anchor,
            } => {
                *control_a = f(*control_a);
                *control_b = f(*control_b);
                *anchor = f(*anchor);
            }
        }
    }
}

/// Whether all of a path lies on one point.
fn is_dot(commands: &[DrawCommand]) -> bool {
    let bounds = anchor_bounds(commands);
    let dot = Point::new(bounds.x_min, bounds.y_min);

    dot == Point::new(bounds.x_max, bounds.y_max)
        && commands.iter().all(|command| match command {
            DrawCommand::MoveTo(_) | DrawCommand::LineTo(_) => true,
            DrawCommand::QuadraticCurveTo { control, .. } => *control == dot,
            DrawCommand::CubicCurveTo {
                control_a,
                control_b,
                ..
            } => *control_a == dot && *control_b == dot,
        })
}

fn anchor_bounds(commands: &[DrawCommand]) -> Rectangle<Twips> {
    let mut bounds = Rectangle::INVALID;

    // A move only counts once something is drawn from it: a drawing starts each path
    // with a move to where the last one ended.
    let mut start = None;

    for command in commands {
        match command {
            DrawCommand::MoveTo(point) => start = Some(*point),
            _ => {
                if let Some(start) = start.take() {
                    bounds = bounds.encompass(start);
                }
                bounds = bounds.encompass(command.end_point());
            }
        }
    }

    bounds
}
