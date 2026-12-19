//! `flash.display.Graphics` builtin/prototype

use crate::avm2::activation::Activation;
use crate::avm2::error::{Error2004Type, make_error_2004, make_error_2007, make_error_2008};
use crate::avm2::function::FunctionArgs;
use crate::avm2::globals::flash::geom::transform::{matrix_to_object, object_to_matrix};
use crate::avm2::globals::slots::flash_display_graphics_bitmap_fill as graphics_bitmap_fill_slots;
use crate::avm2::globals::slots::flash_display_graphics_gradient_fill as graphics_gradient_fill_slots;
use crate::avm2::globals::slots::flash_display_graphics_path as graphics_path_slots;
use crate::avm2::globals::slots::flash_display_graphics_solid_fill as graphics_solid_fill_slots;
use crate::avm2::globals::slots::flash_display_graphics_stroke as graphics_stroke_slots;
use crate::avm2::globals::slots::flash_display_graphics_triangle_path as graphics_triangle_path_slots;
use crate::avm2::object::{ArrayObject, Object, TObject as _, VectorObject};
use crate::avm2::parameters::ParametersExt;
use crate::avm2::value::Value;
use crate::avm2::vector::VectorStorage;
use crate::avm2::{ArrayStorage, Avm2StrRepresentable, Error};
use crate::avm2_stub_method;
use crate::display_object::{DisplayObject, TDisplayObject, TDisplayObjectContainer};
use crate::drawing::Drawing;
use crate::string::{AvmString, WStr};
use either::Either;
use ruffle_macros::Avm2Enum;
use ruffle_render::shape_utils::{DrawCommand, DrawPath, FillRule, GradientType};
use std::f64::consts::FRAC_1_SQRT_2;
use swf::{
    Color, FillStyle, Fixed8, Gradient, GradientInterpolation, GradientRecord, GradientSpread,
    LineCapStyle, LineJoinStyle, LineStyle, Matrix, Point, Twips,
};

/// Convert an RGB `color` and `alpha` argument pair into a `swf::Color`.
/// `alpha` is normalized from 0.0 - 1.0.
fn color_from_args(rgb: u32, alpha: f64) -> Color {
    Color::from_rgb(rgb, (alpha * 255.0) as u8)
}

#[derive(Copy, Clone)]
struct FillColor {
    color: u32,
    alpha: f64,
}

impl FillColor {
    fn to_style(self) -> FillStyle {
        FillStyle::Color(color_from_args(self.color, self.alpha))
    }
}

/// Implements `Graphics.beginFill`.
pub fn begin_fill<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let fill_color = FillColor {
            color: args.get_u32(0),
            alpha: args.get_f64(1),
        };

        if let Some(mut draw) = this.as_drawing() {
            // For some reason, FP treats u32::MAX (and only u32::MAX) as no fill here.
            if fill_color.color == u32::MAX {
                draw.set_fill_style(None);
            } else {
                draw.set_fill_style(Some(fill_color.to_style()));
            }
        }
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.beginBitmapFill`.
pub fn begin_bitmap_fill<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let bitmap = args
            .get_object(activation, 0, "bitmap")?
            .as_bitmap_data()
            .expect("Bitmap argument is ensured to be a BitmapData from actionscript");
        let matrix = if let Some(matrix) = args.try_get_object(1) {
            Matrix::from(object_to_matrix(matrix))
        } else {
            // Users can explicitly pass in `null` to mean identity matrix
            Matrix::IDENTITY
        };
        let is_repeating = args.get_bool(2);
        let is_smoothed = args.get_bool(3);

        let handle = bitmap.bitmap_handle(activation.gc(), activation.context.renderer);

        let bitmap = ruffle_render::bitmap::BitmapInfo {
            handle,
            width: bitmap.width(),
            height: bitmap.height(),
        };
        let scale_matrix = Matrix::scale(
            (Twips::TWIPS_PER_PIXEL as i16).into(),
            (Twips::TWIPS_PER_PIXEL as i16).into(),
        );

        if let Some(mut draw) = this.as_drawing() {
            let id = draw.add_bitmap(bitmap);
            draw.set_fill_style(Some(FillStyle::Bitmap {
                id,
                matrix: matrix * scale_matrix,
                is_smoothed,
                is_repeating,
            }));
        }
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.beginGradientFill`.
pub fn begin_gradient_fill<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let gradient_type = args.get_string(activation, 0);
        let gradient_type = parse_gradient_type(activation, gradient_type)?;
        let colors = args.get_object(activation, 1, "colors")?;
        let alphas = args.try_get_object(2);
        let ratios = args.try_get_object(3);

        let records = build_gradient_records(
            activation,
            &colors.as_array_storage().expect("Guaranteed by AS"),
            alphas,
            ratios,
        )?;

        let matrix = if let Some(matrix) = args.try_get_object(4) {
            Matrix::from(object_to_matrix(matrix))
        } else {
            // Users can explicitly pass in `null` to mean identity matrix
            Matrix::IDENTITY
        };
        let spread = args.get_string(activation, 5);
        let spread = parse_spread_method(spread);
        let interpolation = args.get_string(activation, 6);
        let interpolation = parse_interpolation_method(interpolation);
        let focal_point = args.get_f64(7);

        if let Some(mut draw) = this.as_drawing() {
            match gradient_type {
                GradientType::Linear => {
                    draw.set_fill_style(Some(FillStyle::LinearGradient(Gradient {
                        matrix,
                        spread,
                        interpolation,
                        records,
                    })))
                }
                GradientType::Radial if focal_point == 0.0 => {
                    draw.set_fill_style(Some(FillStyle::RadialGradient(Gradient {
                        matrix,
                        spread,
                        interpolation,
                        records,
                    })))
                }
                _ => draw.set_fill_style(Some(FillStyle::FocalGradient {
                    gradient: Gradient {
                        matrix,
                        spread,
                        interpolation,
                        records,
                    },
                    focal_point: Fixed8::from_f64(focal_point),
                })),
            }
        }
    }
    Ok(Value::Undefined)
}

fn build_gradient_records<'gc>(
    activation: &mut Activation<'_, 'gc>,
    colors: &ArrayStorage<'gc>,
    alphas: Option<Object<'gc>>,
    ratios: Option<Object<'gc>>,
) -> Result<Vec<GradientRecord>, Error<'gc>> {
    let alphas = alphas.as_ref().map(|o| o.as_array_storage().unwrap());
    let ratios = ratios.as_ref().map(|o| o.as_array_storage().unwrap());

    let mut length = colors.length();
    if let Some(ref alphas) = alphas {
        length = length.min(alphas.length());
    }
    if let Some(ref ratios) = ratios {
        length = length.min(ratios.length());
    }

    let mut records = Vec::with_capacity(length);
    for i in 0..length {
        let color = colors
            .get(i)
            .expect("Length should be guaranteed")
            .coerce_to_u32(activation)?;

        let alpha = if let Some(ref alphas) = alphas {
            alphas
                .get(i)
                .expect("Length should be guaranteed")
                .coerce_to_number(activation)? as f32
        } else {
            1.0
        };

        let ratio = if let Some(ref ratios) = ratios {
            let ratio = ratios
                .get(i)
                .expect("Length should be guaranteed")
                .coerce_to_u32(activation)?;
            ratio.clamp(0, 255) as u8
        } else {
            // For example, with length=3: 0/2, 1/2, 2/2.
            ((i * 255) / (length - 1)) as u8
        };

        records.push(GradientRecord {
            ratio,
            color: Color::from_rgb(color, (alpha * 255.0) as u8),
        })
    }
    Ok(records)
}

fn parse_gradient_type<'gc>(
    activation: &mut Activation<'_, 'gc>,
    gradient_type: AvmString<'gc>,
) -> Result<GradientType, Error<'gc>> {
    if &gradient_type == b"linear" {
        Ok(GradientType::Linear)
    } else if &gradient_type == b"radial" {
        Ok(GradientType::Radial)
    } else {
        Err(make_error_2008(activation, "type"))
    }
}

fn parse_interpolation_method(gradient_type: AvmString) -> GradientInterpolation {
    if &gradient_type == b"linearRGB" {
        GradientInterpolation::LinearRgb
    } else {
        GradientInterpolation::Rgb
    }
}

fn parse_spread_method(spread_method: AvmString) -> GradientSpread {
    if &spread_method == b"repeat" {
        GradientSpread::Repeat
    } else if &spread_method == b"reflect" {
        GradientSpread::Reflect
    } else {
        GradientSpread::Pad
    }
}

/// Implements `Graphics.clear`
pub fn clear<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object()
        && let Some(mut draw) = this.as_drawing()
    {
        draw.clear()
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.curveTo`.
pub fn curve_to<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let control_x = args.get_f64(0);
        let control_y = args.get_f64(1);
        let anchor_x = args.get_f64(2);
        let anchor_y = args.get_f64(3);

        if let Some(mut draw) = this.as_drawing() {
            draw.draw_command(DrawCommand::QuadraticCurveTo {
                control: Point::from_pixels(control_x, control_y),
                anchor: Point::from_pixels(anchor_x, anchor_y),
            });
        }
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.endFill`.
pub fn end_fill<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object()
        && let Some(mut draw) = this.as_drawing()
    {
        draw.set_fill_style(None);
    }

    Ok(Value::Undefined)
}

fn caps_to_cap_style(caps: Option<AvmString>) -> LineCapStyle {
    if let Some(caps) = caps {
        if &caps == b"none" {
            LineCapStyle::None
        } else if &caps == b"square" {
            LineCapStyle::Square
        } else {
            LineCapStyle::Round
        }
    } else {
        LineCapStyle::Round
    }
}

fn joints_to_join_style(joints: Option<AvmString>, miter_limit: f64) -> LineJoinStyle {
    if let Some(joints) = joints {
        if &joints == b"miter" {
            LineJoinStyle::Miter(Fixed8::from_f64(miter_limit))
        } else if &joints == b"bevel" {
            LineJoinStyle::Bevel
        } else {
            LineJoinStyle::Round
        }
    } else {
        LineJoinStyle::Round
    }
}

fn scale_mode_to_allow_scale_bits<'gc>(scale_mode: &WStr) -> Result<(bool, bool), Error<'gc>> {
    if scale_mode == b"none" {
        Ok((false, false))
    } else if scale_mode == b"horizontal" {
        Ok((true, false))
    } else if scale_mode == b"vertical" {
        Ok((false, true))
    } else {
        Ok((true, true))
    }
}

/// Implements `Graphics.lineStyle`.
pub fn line_style<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let thickness = args.get_f64(0);

        if thickness.is_nan() {
            if let Some(mut draw) = this.as_drawing() {
                draw.set_line_style(None);
            }
        } else {
            let color = args.get_u32(1);
            let alpha = args.get_f64(2);
            let is_pixel_hinted = args.get_bool(3);
            let scale_mode = args.get_string(activation, 4);
            let caps = caps_to_cap_style(args.try_get_string(5));
            let joints = args.try_get_string(6);
            let miter_limit = args.get_f64(7);

            let width = Twips::from_pixels(thickness.clamp(0.0, 255.0));
            let color = color_from_args(color, alpha);
            let join_style = joints_to_join_style(joints, miter_limit);
            let (allow_scale_x, allow_scale_y) = scale_mode_to_allow_scale_bits(&scale_mode)?;

            let line_style = LineStyle::new()
                .with_width(width)
                .with_color(color)
                .with_start_cap(caps)
                .with_end_cap(caps)
                .with_join_style(join_style)
                .with_allow_scale_x(allow_scale_x)
                .with_allow_scale_y(allow_scale_y)
                .with_is_pixel_hinted(is_pixel_hinted)
                .with_allow_close(false);

            if let Some(mut draw) = this.as_drawing() {
                draw.set_line_style(Some(line_style));
            }
        }
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.lineTo`.
pub fn line_to<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let x = Twips::from_pixels(args.get_f64(0));
        let y = Twips::from_pixels(args.get_f64(1));

        if let Some(mut draw) = this.as_drawing() {
            draw.draw_command(DrawCommand::LineTo(Point::new(x, y)));
        }
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.moveTo`.
pub fn move_to<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let x = Twips::from_pixels(args.get_f64(0));
        let y = Twips::from_pixels(args.get_f64(1));

        if let Some(mut draw) = this.as_drawing() {
            draw.draw_command(DrawCommand::MoveTo(Point::new(x, y)));
        }
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.drawRect`.
pub fn draw_rect<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let x = Twips::from_pixels(args.get_f64(0));
        let y = Twips::from_pixels(args.get_f64(1));
        let width = Twips::from_pixels(args.get_f64(2));
        let height = Twips::from_pixels(args.get_f64(3));

        if let Some(mut draw) = this.as_drawing() {
            draw.draw_command(DrawCommand::MoveTo(Point::new(x, y)));
            draw.draw_command(DrawCommand::LineTo(Point::new(x + width, y)));
            draw.draw_command(DrawCommand::LineTo(Point::new(x + width, y + height)));
            draw.draw_command(DrawCommand::LineTo(Point::new(x, y + height)));
            draw.draw_command(DrawCommand::LineTo(Point::new(x, y)));
        }
    }

    Ok(Value::Undefined)
}

// /// Length between two points on a unit circle that are 45 degrees apart from
// /// one another.
// ///
// /// This constant is `H`, short for 'hypotenuse', because it is also the length
// /// of the hypotenuse formed from the control point triangle of any quadratic
// /// Bezier curve approximating a 45-degree unit circle arc.
// ///
// /// The derivation of this constant - or a similar constant for any other arc
// /// angle hypotenuse - is as follows:
// ///
// /// 1. Call the arc angle `alpha`. In this special case, `alpha` is 45 degrees,
// ///    or one-quarter `PI`.
// /// 2. Consider the triangle formed by the center of the circle and the two
// ///    points at the start and end of the arc. The two other angles will be
// ///    equal, and it and `alpha` sum to 180 degrees. We'll call this angle
// ///    `beta`, and it is equal to `alpha` minus 180 degrees, divided by 2.
// /// 3. Using the law of sines, we know that the sine of `alpha` divided by `H`
// ///    is equal to the sine of `beta` divided by `r`, where `r` is the radius
// ///    of the circle. We can solve for `H` to get the result. Note that since
// ///    this is a unit circle, you won't see a radius term in this constant.
// const H:f64 = (PI * 0.25).sin() / (PI * 0.375).sin();

// /// Length between two control points of a quadratic Bezier curve approximating
// /// a 45-degree arc of a unit circle.
// ///
// /// This constant is critical to calculating the off-curve point of the control
// /// point triangle. We do so by taking the tangents at each on-curve point,
// /// which point in the direction of the off-curve points. Then, we scale one of
// /// those tangent vectors by `A_B` and add it to the on-curve point to get the
// /// off-curve point, constructing our Bezier.
// ///
// /// The derivation of this constant - or a similar constant for any other arc
// /// angle Bezier - is as follows:
// ///
// /// 1. Start with the value of `H` for the given arc angle `alpha`.
// /// 2. Consider the triangle formed by the three control points of our desired
// ///    Bezier curve. We'll call the angle at the off-curve control point
// ///    `delta`, and the two other angles of this triangle are `gamma`.
// /// 3. Because two of the lines of this triangle are tangent lines of the
// ///    circle, they will form a right angle with the normal, which is the same
// ///    as the line between the center of the circle and the point.
// ///    Coincidentally, this right angle is shared between `beta`, meaning that
// ///    we can subtract it from 90 degrees to obtain `gamma`. Or, after some
// ///    elementary algebra, just take half of `alpha`.
// /// 4. We can then derive the value of `delta` by subtracting out the other two
// ///    `gamma`s from 180 degrees. This, again, can be simplified to just
// ///    180 degrees minus `alpha`.
// /// 5. By the law of sines, the sine of `delta` divided by `H` is equal to
// ///    the sine of `gamma` divided by `A_B`. We can then rearrange this to get
// ///    `H` times the sine of `gamma`, divided by the sine of `delta`; which is
// ///    our `A_B` constant.
// const A_B:f64 = H * (PI * 0.125).sin() / (PI * 0.75).sin();

/// A list of five quadratic Bezier control points, intended to approximate the
/// bottom-right quadrant of a unit circle.
///
/// Through coordinate reflections we can obtain the rest of the circle; and
/// with translations and scaling we can obtain any ellipse on the plane.
///
/// Points are stored in counter-clockwise order from 0 degrees to 90 degrees.
const UNIT_CIRCLE_POINTS: [(f64, f64); 5] = [
    (1.0, 0.0),
    (1.0, 0.41421356237309503),
    (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
    (0.4142135623730951, 1.0),
    (0.00000000000000006123233995736766, 1.0),
    // TODO: should the above be just 0.0, instead of whatever Rust printed out?
    // Same with 0.414... not being symmetric
];

/* [
    ((PI * 0.0).cos(), (PI * 0.0).sin()),
    ((PI * 0.0).cos() + *A_B * (PI * 0.0).sin() * -1.0,
    (PI * 0.0).sin() + *A_B * (PI * 0.0).cos()),
    ((PI * 0.25).cos(), (PI * 0.25).sin()),
    ((PI * 0.25).cos() + *A_B * (PI * 0.25).sin() * -1.0,
    (PI * 0.25).sin() + *A_B * (PI * 0.25).cos()),
    ((PI * 0.5).cos(), (PI * 0.5).sin()),
]; */

/// Draw a roundrect.
#[expect(clippy::too_many_arguments)]
fn draw_round_rect_internal(
    draw: &mut Drawing,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    top_left_width: f64,
    top_left_height: f64,
    top_right_width: f64,
    top_right_height: f64,
    bottom_left_width: f64,
    bottom_left_height: f64,
    bottom_right_width: f64,
    bottom_right_height: f64,
) {
    let top_left_width = top_left_width.min(width / 2.0);
    let top_left_height = top_left_height.min(height / 2.0);
    let top_right_width = top_right_width.min(width / 2.0);
    let top_right_height = top_right_height.min(height / 2.0);
    let bottom_left_width = bottom_left_width.min(width / 2.0);
    let bottom_left_height = bottom_left_height.min(height / 2.0);
    let bottom_right_width = bottom_right_width.min(width / 2.0);
    let bottom_right_height = bottom_right_height.min(height / 2.0);

    let ucp = UNIT_CIRCLE_POINTS;

    let br_ellipse_center_x = x + width - bottom_right_width;
    let br_ellipse_center_y = y + height - bottom_right_height;

    let bl_ellipse_center_x = x + bottom_left_width;
    let bl_ellipse_center_y = y + height - bottom_left_height;

    let tl_ellipse_center_x = x + top_left_width;
    let tl_ellipse_center_y = y + top_left_height;

    let tr_ellipse_center_x = x + width - top_right_width;
    let tr_ellipse_center_y = y + top_right_height;

    // We'll start from the bottom-right corner of the rectangle,
    // because that's what Flash Player does.

    // Middle of bottom-right ellipse
    let br_point_x = br_ellipse_center_x + bottom_right_width * ucp[2].0;
    let br_point_y = br_ellipse_center_y + bottom_right_height * ucp[2].1;
    let br_point = Point::from_pixels(br_point_x, br_point_y);

    draw.draw_command(DrawCommand::MoveTo(br_point));

    let br_b_curve_x = br_ellipse_center_x + bottom_right_width * ucp[3].0;
    let br_b_curve_y = br_ellipse_center_y + bottom_right_height * ucp[3].1;
    let br_b_curve = Point::from_pixels(br_b_curve_x, br_b_curve_y);

    let right_b_point_x = br_ellipse_center_x + bottom_right_width * ucp[4].0;
    let right_b_point_y = br_ellipse_center_y + bottom_right_height * ucp[4].1;
    let right_b_point = Point::from_pixels(right_b_point_x, right_b_point_y);

    draw.draw_command(DrawCommand::QuadraticCurveTo {
        control: br_b_curve,
        anchor: right_b_point,
    });

    // Bottom line
    let left_b_point_x = bl_ellipse_center_x + bottom_left_width * ucp[4].0;
    let left_b_point_y = bl_ellipse_center_y + bottom_left_height * ucp[4].1;
    let left_b_point = Point::from_pixels(left_b_point_x, left_b_point_y);

    draw.draw_command(DrawCommand::LineTo(left_b_point));

    // Bottom-left ellipse
    let b_bl_curve_x = bl_ellipse_center_x - bottom_left_width * ucp[3].0;
    let b_bl_curve_y = bl_ellipse_center_y + bottom_left_height * ucp[3].1;
    let b_bl_curve = Point::from_pixels(b_bl_curve_x, b_bl_curve_y);

    let bl_point_x = bl_ellipse_center_x - bottom_left_width * ucp[2].0;
    let bl_point_y = bl_ellipse_center_y + bottom_left_height * ucp[2].1;
    let bl_point = Point::from_pixels(bl_point_x, bl_point_y);

    draw.draw_command(DrawCommand::QuadraticCurveTo {
        control: b_bl_curve,
        anchor: bl_point,
    });

    let bl_l_curve_x = bl_ellipse_center_x - bottom_left_width * ucp[1].0;
    let bl_l_curve_y = bl_ellipse_center_y + bottom_left_height * ucp[1].1;
    let bl_l_curve = Point::from_pixels(bl_l_curve_x, bl_l_curve_y);

    let bottom_l_point_x = bl_ellipse_center_x - bottom_left_width * ucp[0].0;
    let bottom_l_point_y = bl_ellipse_center_y + bottom_left_height * ucp[0].1;
    let bottom_l_point = Point::from_pixels(bottom_l_point_x, bottom_l_point_y);

    draw.draw_command(DrawCommand::QuadraticCurveTo {
        control: bl_l_curve,
        anchor: bottom_l_point,
    });

    // Left side
    let top_l_point_x = tl_ellipse_center_x - top_left_width * ucp[0].0;
    let top_l_point_y = tl_ellipse_center_y - top_left_height * ucp[0].1;
    let top_l_point = Point::from_pixels(top_l_point_x, top_l_point_y);

    draw.draw_command(DrawCommand::LineTo(top_l_point));

    // Top-left ellipse
    let l_tl_curve_x = tl_ellipse_center_x - top_left_width * ucp[1].0;
    let l_tl_curve_y = tl_ellipse_center_y - top_left_height * ucp[1].1;
    let l_tl_curve = Point::from_pixels(l_tl_curve_x, l_tl_curve_y);

    let tl_point_x = tl_ellipse_center_x - top_left_width * ucp[2].0;
    let tl_point_y = tl_ellipse_center_y - top_left_height * ucp[2].1;
    let tl_point = Point::from_pixels(tl_point_x, tl_point_y);

    draw.draw_command(DrawCommand::QuadraticCurveTo {
        control: l_tl_curve,
        anchor: tl_point,
    });

    let tl_t_curve_x = tl_ellipse_center_x - top_left_width * ucp[3].0;
    let tl_t_curve_y = tl_ellipse_center_y - top_left_height * ucp[3].1;
    let tl_t_curve = Point::from_pixels(tl_t_curve_x, tl_t_curve_y);

    let left_t_point_x = tl_ellipse_center_x - top_left_width * ucp[4].0;
    let left_t_point_y = tl_ellipse_center_y - top_left_height * ucp[4].1;
    let left_t_point = Point::from_pixels(left_t_point_x, left_t_point_y);

    draw.draw_command(DrawCommand::QuadraticCurveTo {
        control: tl_t_curve,
        anchor: left_t_point,
    });

    // Top side
    let right_t_point_x = tr_ellipse_center_x + top_right_width * ucp[4].0;
    let right_t_point_y = tr_ellipse_center_y - top_right_height * ucp[4].1;
    let right_t_point = Point::from_pixels(right_t_point_x, right_t_point_y);

    draw.draw_command(DrawCommand::LineTo(right_t_point));

    // Top-right ellipse
    let t_tr_curve_x = tr_ellipse_center_x + top_right_width * ucp[3].0;
    let t_tr_curve_y = tr_ellipse_center_y - top_right_height * ucp[3].1;
    let t_tr_curve = Point::from_pixels(t_tr_curve_x, t_tr_curve_y);

    let tr_point_x = tr_ellipse_center_x + top_right_width * ucp[2].0;
    let tr_point_y = tr_ellipse_center_y - top_right_height * ucp[2].1;
    let tr_point = Point::from_pixels(tr_point_x, tr_point_y);

    draw.draw_command(DrawCommand::QuadraticCurveTo {
        control: t_tr_curve,
        anchor: tr_point,
    });

    let tr_r_curve_x = tr_ellipse_center_x + top_right_width * ucp[1].0;
    let tr_r_curve_y = tr_ellipse_center_y - top_right_height * ucp[1].1;
    let tr_r_curve = Point::from_pixels(tr_r_curve_x, tr_r_curve_y);

    let top_r_point_x = tr_ellipse_center_x + top_right_width * ucp[0].0;
    let top_r_point_y = tr_ellipse_center_y - top_right_height * ucp[0].1;
    let top_r_point = Point::from_pixels(top_r_point_x, top_r_point_y);

    draw.draw_command(DrawCommand::QuadraticCurveTo {
        control: tr_r_curve,
        anchor: top_r_point,
    });

    // Right side & other half of bottom-right ellipse
    let bottom_r_point_x = br_ellipse_center_x + bottom_right_width * ucp[0].0;
    let bottom_r_point_y = br_ellipse_center_y + bottom_right_height * ucp[0].1;
    let bottom_r_point = Point::from_pixels(bottom_r_point_x, bottom_r_point_y);

    draw.draw_command(DrawCommand::LineTo(bottom_r_point));

    let r_br_curve_x = br_ellipse_center_x + bottom_right_width * ucp[1].0;
    let r_br_curve_y = br_ellipse_center_y + bottom_right_height * ucp[1].1;
    let r_br_curve = Point::from_pixels(r_br_curve_x, r_br_curve_y);

    draw.draw_command(DrawCommand::QuadraticCurveTo {
        control: r_br_curve,
        anchor: br_point,
    });
}

/// Implements `Graphics.drawRoundRect`.
pub fn draw_round_rect<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let x = args.get_f64(0);
        let y = args.get_f64(1);
        let width = args.get_f64(2);
        let height = args.get_f64(3);
        let ellipse_width = args.get_f64(4);
        let mut ellipse_height = args.get_f64(5);

        if ellipse_height.is_nan() {
            ellipse_height = ellipse_width;
        }

        if let Some(mut draw) = this.as_drawing() {
            draw_round_rect_internal(
                &mut draw,
                x,
                y,
                width,
                height,
                ellipse_width / 2.0,
                ellipse_height / 2.0,
                ellipse_width / 2.0,
                ellipse_height / 2.0,
                ellipse_width / 2.0,
                ellipse_height / 2.0,
                ellipse_width / 2.0,
                ellipse_height / 2.0,
            );
        }
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.drawRoundRectComplex`
pub fn draw_round_rect_complex<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let x = args.get_f64(0);
        let y = args.get_f64(1);
        let width = args.get_f64(2);
        let height = args.get_f64(3);
        let top_left = args.get_f64(4);
        let top_right = args.get_f64(5);
        let bottom_left = args.get_f64(6);
        let bottom_right = args.get_f64(7);

        if let Some(mut draw) = this.as_drawing() {
            draw_round_rect_internal(
                &mut draw,
                x,
                y,
                width,
                height,
                top_left,
                top_left,
                top_right,
                top_right,
                bottom_left,
                bottom_left,
                bottom_right,
                bottom_right,
            );
        }
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.drawCircle`.
pub fn draw_circle<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let x = args.get_f64(0);
        let y = args.get_f64(1);
        let radius = args.get_f64(2);

        if let Some(mut draw) = this.as_drawing() {
            draw_round_rect_internal(
                &mut draw,
                x - radius,
                y - radius,
                radius * 2.0,
                radius * 2.0,
                radius,
                radius,
                radius,
                radius,
                radius,
                radius,
                radius,
                radius,
            );
        }
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.drawEllipse`.
pub fn draw_ellipse<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let x = args.get_f64(0);
        let y = args.get_f64(1);
        let width = args.get_f64(2);
        let height = args.get_f64(3);

        if let Some(mut draw) = this.as_drawing() {
            draw_round_rect_internal(
                &mut draw,
                x,
                y,
                width,
                height,
                width / 2.0,
                height / 2.0,
                width / 2.0,
                height / 2.0,
                width / 2.0,
                height / 2.0,
                width / 2.0,
                height / 2.0,
            )
        }
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.lineGradientStyle`
pub fn line_gradient_style<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let gradient_type = args.get_string(activation, 0);
        let gradient_type = parse_gradient_type(activation, gradient_type)?;
        let colors = args.get_object(activation, 1, "colors")?;
        let alphas = args.try_get_object(2);
        let ratios = args.try_get_object(3);

        let records = build_gradient_records(
            activation,
            &colors.as_array_storage().expect("Guaranteed by AS"),
            alphas,
            ratios,
        )?;
        let matrix = if let Some(matrix) = args.try_get_object(4) {
            Matrix::from(object_to_matrix(matrix))
        } else {
            // Users can explicitly pass in `null` to mean identity matrix
            Matrix::IDENTITY
        };
        let spread = args.get_string(activation, 5);
        let spread = parse_spread_method(spread);
        let interpolation = args.get_string(activation, 6);
        let interpolation = parse_interpolation_method(interpolation);
        let focal_point = args.get_f64(7);

        if let Some(mut draw) = this.as_drawing() {
            match gradient_type {
                GradientType::Linear => {
                    draw.set_line_fill_style(FillStyle::LinearGradient(Gradient {
                        matrix,
                        spread,
                        interpolation,
                        records,
                    }))
                }
                GradientType::Radial if focal_point == 0.0 => {
                    draw.set_line_fill_style(FillStyle::RadialGradient(Gradient {
                        matrix,
                        spread,
                        interpolation,
                        records,
                    }))
                }
                _ => draw.set_line_fill_style(FillStyle::FocalGradient {
                    gradient: Gradient {
                        matrix,
                        spread,
                        interpolation,
                        records,
                    },
                    focal_point: Fixed8::from_f64(focal_point),
                }),
            }
        }
    }
    Ok(Value::Undefined)
}

/// Implements `Graphics.cubicCurveTo`
pub fn cubic_curve_to<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let control_a_x = args.get_f64(0);
        let control_a_y = args.get_f64(1);
        let control_b_x = args.get_f64(2);
        let control_b_y = args.get_f64(3);
        let anchor_x = args.get_f64(4);
        let anchor_y = args.get_f64(5);

        if let Some(mut draw) = this.as_drawing() {
            draw.draw_command(DrawCommand::CubicCurveTo {
                control_a: Point::from_pixels(control_a_x, control_a_y),
                control_b: Point::from_pixels(control_b_x, control_b_y),
                anchor: Point::from_pixels(anchor_x, anchor_y),
            });
        }
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.copyFrom`
pub fn copy_from<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let source = args
            .get_object(activation, 0, "sourceGraphics")?
            .as_display_object()
            .expect("Bad sourceGraphics");

        let source = source
            .as_drawing()
            .expect("Missing drawing for sourceGraphics");

        let mut target_drawing = this.as_drawing().expect("Missing drawing for target");

        target_drawing.clone_from(&source);
    }
    Ok(Value::Undefined)
}

/// Implements `Graphics.drawPath`
pub fn draw_path<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    let this = this.as_display_object().unwrap();
    let mut drawing = this.as_drawing().unwrap();
    let commands = args.get_object(activation, 0, "commands")?;
    let data = args.get_object(activation, 1, "data")?;
    let fill_rule = args
        .get_string(activation, 2)
        .parse()
        .map_err(|_| make_error_2008(activation, "winding"))?;

    // FIXME - implement fill behavior described in the Flash docs
    // (which is different from just running each command sequentially on `Graphics`)
    avm2_stub_method!(
        activation,
        "flash.display.Graphics",
        "drawPath",
        "fill behavior"
    );

    let commands = commands
        .as_vector_storage()
        .expect("commands is not a Vector");
    let data = data.as_vector_storage().expect("data is not a Vector");

    process_commands(activation, &mut drawing, &commands, &data, fill_rule)?;

    Ok(Value::Undefined)
}

/// Implements `Graphics.drawTriangles`
pub fn draw_triangles<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object()
        && let Some(mut drawing) = this.as_drawing()
    {
        let vertices = args.get_object(activation, 0, "vertices")?;

        let indices = args.try_get_object(1);

        let uvt_data = args.try_get_object(2);

        let culling = {
            let culling = args.get_string(activation, 3);
            TriangleCulling::from_avm2_str(&culling)
                .ok_or_else(|| make_error_2004(activation, Error2004Type::ArgumentError))?
        };

        // FIXME Triangles should be drawn using non-zero winding rule.
        //   When fixed, update output.expected.png of avm2/graphics_draw_triangles.
        avm2_stub_method!(
            activation,
            "flash.display.Graphics",
            "drawTriangles",
            "winding behavior"
        );

        if uvt_data.is_some() {
            avm2_stub_method!(
                activation,
                "flash.display.Graphics",
                "drawTriangles",
                "with uvt data"
            );
        }

        draw_triangles_internal(
            activation,
            &mut drawing,
            &vertices,
            indices.as_ref(),
            uvt_data.as_ref(),
            culling,
        )?;
    }

    Ok(Value::Undefined)
}

/// Like [`slice::as_chunks`], but returns `None` if the slice length
/// is not a multiple of `N`.
trait AsChunksExact<T> {
    fn as_chunks_exact<const N: usize>(&self) -> Option<&[[T; N]]>;
}

impl<T> AsChunksExact<T> for [T] {
    fn as_chunks_exact<const N: usize>(&self) -> Option<&[[T; N]]> {
        let (chunks, remainder) = self.as_chunks::<N>();

        remainder.is_empty().then_some(chunks)
    }
}

/// Parsed and validated triangle geometry for `Graphics.drawTriangles`.
///
/// # Invariants
///
/// * `vertices`, `indices`, and `triangles` are non-empty.
/// * Every value in `indices` is `< vertices.len()`. Flash stops at the first
///   out-of-bounds index, so any trailing triples that would have been out of
///   bounds are dropped at construction time.
enum TriangleData {
    /// Triangles described by shared `vertices` and triples of indices into
    /// that array.
    Indexed {
        vertices: Box<[Point<Twips>]>,
        indices: Box<[[u32; 3]]>,
    },
    /// Triangles described as independent vertex triples.
    Sequential { triangles: Box<[[Point<Twips>; 3]]> },
}

impl TriangleData {
    /// Parses raw `Graphics.drawTriangles` arguments into a validated
    /// [`TriangleData`].
    ///
    /// Returns `Ok(None)` for inputs that produce no triangles (empty
    /// vertices, empty indices, or all indices out of bounds).
    fn new<'gc>(
        activation: &mut Activation<'_, 'gc>,
        vertices: &Object<'gc>,
        indices: Option<&Object<'gc>>,
    ) -> Result<Option<Self>, Error<'gc>> {
        let vertex_storage = vertices
            .as_vector_storage()
            .expect("vertices is not a Vector");

        let vertex_pairs = vertex_storage
            .storage()
            .as_chunks_exact::<2>()
            .ok_or_else(|| make_error_2004(activation, Error2004Type::ArgumentError))?;

        if vertex_pairs.is_empty() {
            return Ok(None);
        }

        if let Some(indices) = indices {
            let indices_storage = indices
                .as_vector_storage()
                .expect("indices is not a Vector");

            let index_triples = indices_storage
                .storage()
                .as_chunks_exact::<3>()
                .ok_or_else(|| make_error_2004(activation, Error2004Type::ArgumentError))?;

            if index_triples.is_empty() {
                return Ok(None);
            }

            let vertices = vertex_pairs
                .iter()
                .map(|pair| make_point(pair))
                .collect::<Box<_>>();

            let num_vertices = vertices.len();

            // `Vector.<int>` elements are always `Value::Integer`
            let indices: Box<_> = index_triples
                .iter()
                .map(|[i0, i1, i2]| [i0.as_u32(), i1.as_u32(), i2.as_u32()])
                // Flash stops at the first out-of-bounds index.
                .take_while(|tri| tri.iter().all(|&i| (i as usize) < num_vertices))
                .collect();

            if indices.is_empty() {
                return Ok(None);
            }

            Ok(Some(Self::Indexed { vertices, indices }))
        } else {
            let vertex_triples = vertex_pairs
                .as_chunks_exact::<3>()
                .ok_or_else(|| make_error_2004(activation, Error2004Type::ArgumentError))?;

            let triangles = vertex_triples
                .iter()
                .map(|[p0, p1, p2]| [make_point(p0), make_point(p1), make_point(p2)])
                .collect::<Box<_>>();

            Ok(Some(Self::Sequential { triangles }))
        }
    }

    fn iter_triangles(&self) -> impl Iterator<Item = [Point<Twips>; 3]> + '_ {
        match self {
            Self::Indexed { vertices, indices } => {
                Either::Left(indices.iter().map(|&[i0, i1, i2]| {
                    [
                        vertices[i0 as usize],
                        vertices[i1 as usize],
                        vertices[i2 as usize],
                    ]
                }))
            }
            Self::Sequential { triangles } => Either::Right(triangles.iter().copied()),
        }
    }
}

fn make_point([x, y]: &[Value; 2]) -> Point<Twips> {
    let x = Twips::from_pixels(x.as_f64());
    let y = Twips::from_pixels(y.as_f64());

    Point::new(x, y)
}

#[derive(Debug, Clone, Copy, Avm2Enum)]
enum TriangleCulling {
    #[avm2_variant("none")]
    None,
    #[avm2_variant("positive")]
    Positive,
    #[avm2_variant("negative")]
    Negative,
}

impl TriangleCulling {
    #[inline]
    fn cull(self, points: [Point<Twips>; 3]) -> bool {
        fn triangle_orientation([a, b, c]: [Point<Twips>; 3]) -> i64 {
            let ax = a.x.get() as i64;
            let ay = a.y.get() as i64;
            let bx = b.x.get() as i64;
            let by = b.y.get() as i64;
            let cx = c.x.get() as i64;
            let cy = c.y.get() as i64;
            (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
        }

        match self {
            Self::None => false,
            Self::Positive => triangle_orientation(points) >= 0,
            Self::Negative => triangle_orientation(points) <= 0,
        }
    }
}

fn draw_triangles_internal<'gc>(
    activation: &mut Activation<'_, 'gc>,
    drawing: &mut Drawing,
    vertices: &Object<'gc>,
    indices: Option<&Object<'gc>>,
    _uvt_data: Option<&Object<'gc>>,
    culling: TriangleCulling,
) -> Result<(), Error<'gc>> {
    let Some(data) = TriangleData::new(activation, vertices, indices)? else {
        return Ok(());
    };

    for [a, b, c] in data.iter_triangles().filter(|&tri| !culling.cull(tri)) {
        drawing.draw_command(DrawCommand::MoveTo(a));
        drawing.draw_command(DrawCommand::LineTo(b));
        drawing.draw_command(DrawCommand::LineTo(c));
        drawing.draw_command(DrawCommand::LineTo(a));
    }

    Ok(())
}

/// Implements `Graphics.drawGraphicsData`
pub fn draw_graphics_data<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(vector) = args
        .get_object(activation, 0, "graphicsData")?
        .as_vector_storage()
    {
        let this = this.as_display_object().expect("Bad this");

        if let Some(mut drawing) = this.as_drawing() {
            for elem in vector.iter() {
                if let Some(obj) = elem.as_object() {
                    handle_igraphics_data(activation, &mut drawing, &obj)?;
                }
            }
        };
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.lineBitmapStyle`
pub fn line_bitmap_style<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();

    if let Some(this) = this.as_display_object() {
        let bitmap = args
            .get_object(activation, 0, "bitmap")?
            .as_bitmap_data()
            .expect("Bitmap argument is ensured to be a BitmapData from actionscript");
        let matrix = if let Some(matrix) = args.try_get_object(1) {
            Matrix::from(object_to_matrix(matrix))
        } else {
            // Users can explicitly pass in `null` to mean identity matrix
            Matrix::IDENTITY
        };
        let is_repeating = args.get_bool(2);
        let is_smoothed = args.get_bool(3);

        let handle = bitmap.bitmap_handle(activation.gc(), activation.context.renderer);

        let bitmap = ruffle_render::bitmap::BitmapInfo {
            handle,
            width: bitmap.width(),
            height: bitmap.height(),
        };
        let scale_matrix = Matrix::scale(
            (Twips::TWIPS_PER_PIXEL as i16).into(),
            (Twips::TWIPS_PER_PIXEL as i16).into(),
        );

        if let Some(mut draw) = this.as_drawing() {
            let id = draw.add_bitmap(bitmap);
            draw.set_line_fill_style(FillStyle::Bitmap {
                id,
                matrix: matrix * scale_matrix,
                is_smoothed,
                is_repeating,
            });
        }
    }

    Ok(Value::Undefined)
}

/// Implements `Graphics.readGraphicsData`
///
/// Every fill comes out as its fill object, a `GraphicsPath` and a `GraphicsEndFill`; every
/// stroke as a `GraphicsStroke`, a `GraphicsPath` and a `GraphicsStroke` without thickness that
/// ends it -- so drawing the result with `drawGraphicsData` draws the same picture, and code that
/// walks it (collision outlines, recolouring) finds each path right after its style.
///
/// With `recurse`, the children follow in render order, transformed into this object's space.
pub fn read_graphics_data<'gc>(
    activation: &mut Activation<'_, 'gc>,
    this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let this = this.as_object().unwrap();
    let recurse = args.get_bool(0);

    let mut result = Vec::new();
    if let Some(display_object) = this.as_display_object() {
        read_display_object_graphics(
            activation,
            display_object,
            Matrix::IDENTITY,
            recurse,
            &mut result,
        )?;
    }

    let value_type = activation.avm2().class_defs().igraphicsdata;
    let storage = VectorStorage::from_values(result, false, Some(value_type));
    Ok(VectorObject::from_vector(storage, activation).into())
}

fn read_display_object_graphics<'gc>(
    activation: &mut Activation<'_, 'gc>,
    display_object: DisplayObject<'gc>,
    matrix: Matrix,
    recurse: bool,
    result: &mut Vec<Value<'gc>>,
) -> Result<(), Error<'gc>> {
    let drawing = match display_object {
        // A timeline shape keeps its SWF shape until script draws on it; reading must not
        // create a drawing, or the shape would render that (empty) drawing from then on.
        DisplayObject::Graphic(graphic) => Some(graphic.read_drawing()),
        _ => display_object.as_drawing().map(|drawing| drawing.clone()),
    };
    if let Some(drawing) = drawing {
        for path in drawing.draw_paths() {
            push_draw_path(activation, &path, matrix, result)?;
        }
    }

    if recurse && let Some(container) = display_object.as_container() {
        for index in 0..container.num_children() {
            if let Some(child) = container.child_by_index(index) {
                let child_matrix = matrix * Matrix::from(child.base().matrix());
                read_display_object_graphics(activation, child, child_matrix, true, result)?;
            }
        }
    }

    Ok(())
}

fn push_draw_path<'gc>(
    activation: &mut Activation<'_, 'gc>,
    path: &DrawPath<'_>,
    matrix: Matrix,
    result: &mut Vec<Value<'gc>>,
) -> Result<(), Error<'gc>> {
    match path {
        DrawPath::Fill {
            style,
            commands,
            winding_rule,
        } => {
            if let Some(fill) = fill_style_to_object(activation, style, matrix)? {
                result.push(fill);
            }
            result.push(graphics_path_object(
                activation,
                commands,
                matrix,
                *winding_rule,
                false,
            )?);
            let end_fill = activation.avm2().class_defs().graphicsendfill;
            result.push(construct_class(activation, end_fill, &[])?);
        }
        DrawPath::Stroke {
            style,
            commands,
            is_closed,
        } => {
            result.push(line_style_to_object(activation, style, matrix)?);
            result.push(graphics_path_object(
                activation,
                commands,
                matrix,
                FillRule::NonZero,
                *is_closed,
            )?);
            let stroke = activation.avm2().class_defs().graphicsstroke;
            result.push(construct_class(activation, stroke, &[f64::NAN.into()])?);
            let end_fill = activation.avm2().class_defs().graphicsendfill;
            result.push(construct_class(activation, end_fill, &[])?);
        }
    }
    Ok(())
}

fn construct_class<'gc>(
    activation: &mut Activation<'_, 'gc>,
    class: crate::avm2::Class<'gc>,
    args: &[Value<'gc>],
) -> Result<Value<'gc>, Error<'gc>> {
    let class_object = class
        .class_object()
        .expect("flash.display graphics data classes have a class object");
    class_object.construct(activation, args)
}

fn fill_style_to_object<'gc>(
    activation: &mut Activation<'_, 'gc>,
    style: &FillStyle,
    matrix: Matrix,
) -> Result<Option<Value<'gc>>, Error<'gc>> {
    let (gradient_type, gradient, focal_point) = match style {
        FillStyle::Color(color) => {
            let solid_fill = activation.avm2().class_defs().graphicssolidfill;
            let args = [
                f64::from(color.to_rgb()).into(),
                (f64::from(color.a) / 255.0).into(),
            ];
            return construct_class(activation, solid_fill, &args).map(Some);
        }
        FillStyle::LinearGradient(gradient) => ("linear", gradient, 0.0),
        FillStyle::RadialGradient(gradient) => ("radial", gradient, 0.0),
        FillStyle::FocalGradient {
            gradient,
            focal_point,
        } => ("radial", gradient, focal_point.to_f64()),
        FillStyle::Bitmap { .. } => {
            avm2_stub_method!(
                activation,
                "flash.display.Graphics",
                "readGraphicsData",
                "with bitmap fills"
            );
            return Ok(None);
        }
    };

    let mut colors = Vec::with_capacity(gradient.records.len());
    let mut alphas = Vec::with_capacity(gradient.records.len());
    let mut ratios = Vec::with_capacity(gradient.records.len());
    for record in &gradient.records {
        colors.push(Some(f64::from(record.color.to_rgba()).into()));
        alphas.push(Some((f64::from(record.color.a) / 255.0).into()));
        ratios.push(Some(f64::from(record.ratio).into()));
    }
    let colors = ArrayObject::from_storage(activation.context, ArrayStorage::from_storage(colors));
    let alphas = ArrayObject::from_storage(activation.context, ArrayStorage::from_storage(alphas));
    let ratios = ArrayObject::from_storage(activation.context, ArrayStorage::from_storage(ratios));
    let gradient_matrix = matrix_to_object((matrix * gradient.matrix).into(), activation)?;
    let spread_method = match gradient.spread {
        GradientSpread::Pad => "pad",
        GradientSpread::Reflect => "reflect",
        GradientSpread::Repeat => "repeat",
    };
    let interpolation_method = match gradient.interpolation {
        GradientInterpolation::Rgb => "rgb",
        GradientInterpolation::LinearRgb => "linearRGB",
    };

    let args = [
        AvmString::new_utf8(activation.gc(), gradient_type).into(),
        colors.into(),
        alphas.into(),
        ratios.into(),
        gradient_matrix,
        AvmString::new_utf8(activation.gc(), spread_method).into(),
        AvmString::new_utf8(activation.gc(), interpolation_method).into(),
        ((focal_point * 255.0).round() / 255.0).into(),
    ];
    let gradient_fill = activation.avm2().class_defs().graphicsgradientfill;
    construct_class(activation, gradient_fill, &args).map(Some)
}

fn line_style_to_object<'gc>(
    activation: &mut Activation<'_, 'gc>,
    style: &LineStyle,
    matrix: Matrix,
) -> Result<Value<'gc>, Error<'gc>> {
    // Flash preserves the width and fill when reading a stroke, but reports the other
    // stroke properties with their default values.
    let fill = fill_style_to_object(activation, style.fill_style(), matrix)?.unwrap_or(Value::Null);

    // Use the same average scale as normal stroke rendering. The serialized width is
    // quantized back to twips, matching Flash's twentieth-of-a-pixel output steps.
    let scale_x = f32::abs(matrix.a.to_f32() + matrix.c.to_f32());
    let scale_y = f32::abs(matrix.b.to_f32() + matrix.d.to_f32());
    let scale = f64::from(((scale_x * scale_x + scale_y * scale_y) / 2.0).sqrt());
    let width = style.width().to_pixels() * scale;
    let width = Twips::new((width * Twips::TWIPS_PER_PIXEL as f64).round() as i32).to_pixels();

    let args = [
        width.into(),
        false.into(),
        AvmString::new_utf8(activation.gc(), "normal").into(),
        AvmString::new_utf8(activation.gc(), "none").into(),
        AvmString::new_utf8(activation.gc(), "round").into(),
        3.0.into(),
        fill,
    ];
    let stroke = activation.avm2().class_defs().graphicsstroke;
    construct_class(activation, stroke, &args)
}

fn rotate_closed_commands(commands: &mut Vec<DrawCommand>) {
    if commands.len() < 3
        || !matches!(commands.first(), Some(DrawCommand::MoveTo(_)))
        || commands[1..]
            .iter()
            .any(|command| matches!(command, DrawCommand::MoveTo(_)))
    {
        return;
    }

    let first_segment = commands.remove(1);
    let endpoint = match first_segment {
        DrawCommand::LineTo(point) => point,
        DrawCommand::QuadraticCurveTo { anchor, .. } => anchor,
        DrawCommand::CubicCurveTo { anchor, .. } => anchor,
        DrawCommand::MoveTo(_) => unreachable!(),
    };
    commands[0] = DrawCommand::MoveTo(endpoint);
    commands.push(first_segment);
}

fn normalize_commands(commands: &[DrawCommand]) -> Vec<DrawCommand> {
    let mut normalized = Vec::with_capacity(commands.len());
    let mut cursor = Point::ZERO;
    for command in commands {
        match *command {
            DrawCommand::MoveTo(point) => {
                if matches!(normalized.last(), Some(DrawCommand::MoveTo(_))) {
                    normalized.pop();
                }
                normalized.push(command.clone());
                cursor = point;
            }
            DrawCommand::LineTo(point) => {
                normalized.push(command.clone());
                cursor = point;
            }
            DrawCommand::QuadraticCurveTo { anchor, .. } => {
                normalized.push(command.clone());
                cursor = anchor;
            }
            DrawCommand::CubicCurveTo {
                control_a,
                control_b,
                anchor,
            } => {
                for (control, anchor) in cubic_to_quadratics(cursor, control_a, control_b, anchor) {
                    normalized.push(DrawCommand::QuadraticCurveTo { control, anchor });
                }
                cursor = anchor;
            }
        }
    }
    normalized
}

fn cubic_to_quadratics(
    start: Point<Twips>,
    control_a: Point<Twips>,
    control_b: Point<Twips>,
    anchor: Point<Twips>,
) -> Vec<(Point<Twips>, Point<Twips>)> {
    fn pixels(point: Point<Twips>) -> [f64; 2] {
        [point.x.to_pixels(), point.y.to_pixels()]
    }
    fn point(point: [f64; 2]) -> Point<Twips> {
        Point::new(
            Twips::new((point[0] * Twips::TWIPS_PER_PIXEL as f64).round() as i32),
            Twips::new((point[1] * Twips::TWIPS_PER_PIXEL as f64).round() as i32),
        )
    }
    fn eval(p: &[[f64; 2]; 4], t: f64) -> [f64; 2] {
        let mt = 1.0 - t;
        [
            mt * mt * mt * p[0][0]
                + 3.0 * mt * mt * t * p[1][0]
                + 3.0 * mt * t * t * p[2][0]
                + t * t * t * p[3][0],
            mt * mt * mt * p[0][1]
                + 3.0 * mt * mt * t * p[1][1]
                + 3.0 * mt * t * t * p[2][1]
                + t * t * t * p[3][1],
        ]
    }
    fn split_once(p: &[[f64; 2]; 4], t: f64) -> ([[f64; 2]; 4], [[f64; 2]; 4]) {
        let lerp = |a: [f64; 2], b: [f64; 2]| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let q0 = lerp(p[0], p[1]);
        let q1 = lerp(p[1], p[2]);
        let q2 = lerp(p[2], p[3]);
        let r0 = lerp(q0, q1);
        let r1 = lerp(q1, q2);
        let s = lerp(r0, r1);
        ([p[0], q0, r0, s], [s, r1, q2, p[3]])
    }
    fn split_range(p: &[[f64; 2]; 4], t0: f64, t1: f64) -> [[f64; 2]; 4] {
        if t0 == 0.0 {
            return split_once(p, t1).0;
        }
        let (_, right) = split_once(p, t0);
        split_once(&right, (t1 - t0) / (1.0 - t0)).0
    }
    fn quadratic_control(p: &[[f64; 2]; 4]) -> [f64; 2] {
        [
            (3.0 * p[1][0] - p[0][0] + 3.0 * p[2][0] - p[3][0]) / 4.0,
            (3.0 * p[1][1] - p[0][1] + 3.0 * p[2][1] - p[3][1]) / 4.0,
        ]
    }

    let p = [
        pixels(start),
        pixels(control_a),
        pixels(control_b),
        pixels(anchor),
    ];
    let x = p[0][0] - 3.0 * p[1][0] + 3.0 * p[2][0] - p[3][0];
    let y = p[0][1] - 3.0 * p[1][1] + 3.0 * p[2][1] - p[3][1];
    let error = x * x + y * y;
    // Flash approximates cubics to within a tenth of a pixel, recursively halving them,
    // so the segment count is always a power of two. The 576 constant is empirical.
    let segments = (error / (576.0 * 0.1 * 0.1)).powf(1.0 / 6.0).ceil() as usize;
    let count = segments.next_power_of_two().max(1);

    let mut result = Vec::with_capacity(count);
    for index in 0..count {
        let t0 = index as f64 / count as f64;
        let t1 = if index + 1 == count {
            1.0
        } else {
            (index + 1) as f64 / count as f64
        };
        let part = split_range(&p, t0, t1);
        result.push((point(quadratic_control(&part)), point(eval(&p, t1))));
    }
    result
}

fn graphics_path_object<'gc>(
    activation: &mut Activation<'_, 'gc>,
    commands: &[DrawCommand],
    matrix: Matrix,
    winding_rule: FillRule,
    is_closed: bool,
) -> Result<Value<'gc>, Error<'gc>> {
    // flash.display.GraphicsPathCommand
    const MOVE_TO: i32 = 1;
    const LINE_TO: i32 = 2;
    const CURVE_TO: i32 = 3;

    let mut commands = normalize_commands(commands);
    if is_closed {
        rotate_closed_commands(&mut commands);
    }
    let mut path_commands = Vec::with_capacity(commands.len());
    let mut path_data = Vec::with_capacity(commands.len() * 2);
    let mut push_point = |point: Point<Twips>| {
        let point = matrix * point;
        path_data.push(point.x.to_pixels().into());
        path_data.push(point.y.to_pixels().into());
    };
    for command in &commands {
        match *command {
            DrawCommand::MoveTo(point) => {
                path_commands.push(MOVE_TO.into());
                push_point(point);
            }
            DrawCommand::LineTo(point) => {
                path_commands.push(LINE_TO.into());
                push_point(point);
            }
            DrawCommand::QuadraticCurveTo { control, anchor } => {
                path_commands.push(CURVE_TO.into());
                push_point(control);
                push_point(anchor);
            }
            DrawCommand::CubicCurveTo { .. } => {
                unreachable!("cubic curves are split into quadratic curves")
            }
        }
    }

    let int_class = activation.avm2().class_defs().int;
    let commands = VectorStorage::from_values(path_commands, false, Some(int_class));
    let commands = VectorObject::from_vector(commands, activation);
    let number_class = activation.avm2().class_defs().number;
    let data = VectorStorage::from_values(path_data, false, Some(number_class));
    let data = VectorObject::from_vector(data, activation);
    let winding = match winding_rule {
        FillRule::EvenOdd => "evenOdd",
        FillRule::NonZero => "nonZero",
    };

    let args = [
        commands.into(),
        data.into(),
        AvmString::new_utf8(activation.gc(), winding).into(),
    ];
    let graphics_path = activation.avm2().class_defs().graphicspath;
    construct_class(activation, graphics_path, &args)
}

fn read_point<'gc>(
    activation: &mut Activation<'_, 'gc>,
    data: &VectorStorage<'gc>,
    data_index: &mut usize,
) -> Option<Point<Twips>> {
    let x = data.get(*data_index, activation).ok()?.as_f64();

    let y = data.get(*data_index + 1, activation).ok()?.as_f64();

    *data_index += 2;

    Some(Point {
        x: Twips::from_pixels(x),
        y: Twips::from_pixels(y),
    })
}

fn process_commands<'gc>(
    activation: &mut Activation<'_, 'gc>,
    drawing: &mut Drawing,
    commands: &VectorStorage<'gc>,
    data: &VectorStorage<'gc>,
    fill_rule: FillRule,
) -> Result<(), Error<'gc>> {
    // Flash special cases this, and doesn't throw an error,
    // even if data has odd number of coordinates.
    if commands.length() == 0 {
        return Ok(());
    }

    // This error is always thrown at this point,
    // no matter if data is superfluous.
    if !data.length().is_multiple_of(2) {
        return Err(make_error_2004(activation, Error2004Type::ArgumentError));
    }

    drawing.set_fill_rule(Some(fill_rule));

    fn process_command<'gc>(
        activation: &mut Activation<'_, 'gc>,
        drawing: &mut Drawing,
        data: &VectorStorage<'gc>,
        command: i32,
        data_index: &mut usize,
    ) -> Option<()> {
        // Flash ignores commands which do not have data associated with them.
        match command {
            // NO_OP
            0 => {}
            // MOVE_TO
            1 => {
                let point = read_point(activation, data, data_index)?;
                drawing.draw_command(DrawCommand::MoveTo(point));
            }
            // LINE_TO
            2 => {
                let point = read_point(activation, data, data_index)?;
                drawing.draw_command(DrawCommand::LineTo(point));
            }
            // CURVE_TO
            3 => {
                let control = read_point(activation, data, data_index)?;
                let anchor = read_point(activation, data, data_index)?;
                drawing.draw_command(DrawCommand::QuadraticCurveTo { control, anchor });
            }
            // WIDE_MOVE_TO
            4 => {
                *data_index += 2;
                let point = read_point(activation, data, data_index)?;
                drawing.draw_command(DrawCommand::MoveTo(point));
            }
            // WIDE_LINE_TO
            5 => {
                *data_index += 2;
                let point = read_point(activation, data, data_index)?;
                drawing.draw_command(DrawCommand::LineTo(point));
            }
            // CUBIC_CURVE_TO
            6 => {
                let control_a = read_point(activation, data, data_index)?;
                let control_b = read_point(activation, data, data_index)?;
                let anchor = read_point(activation, data, data_index)?;
                drawing.draw_command(DrawCommand::CubicCurveTo {
                    control_a,
                    control_b,
                    anchor,
                });
            }
            _ => {
                // Unknown commands stop processing
                return None;
            }
        }
        Some(())
    }

    let mut data_index = 0;
    for i in 0..commands.length() {
        let command = commands
            .get(i, activation)
            .expect("missing command")
            .as_i32();

        if process_command(activation, drawing, data, command, &mut data_index).is_none() {
            break;
        }
    }

    // Reset winding rule after drawing commands
    drawing.set_fill_rule(None);

    Ok(())
}

fn handle_igraphics_data<'gc>(
    activation: &mut Activation<'_, 'gc>,
    drawing: &mut Drawing,
    obj: &Object<'gc>,
) -> Result<(), Error<'gc>> {
    let class = obj.instance_class();

    if class == activation.avm2().class_defs().graphicsbitmapfill {
        let style = handle_bitmap_fill(activation, drawing, obj)?;
        drawing.set_fill_style(Some(style));
    } else if class == activation.avm2().class_defs().graphicsendfill {
        drawing.set_fill_style(None);
    } else if class == activation.avm2().class_defs().graphicsgradientfill {
        let style = handle_gradient_fill(activation, obj)?;
        drawing.set_fill_style(Some(style));
    } else if class == activation.avm2().class_defs().graphicspath {
        let commands = obj.get_slot(graphics_path_slots::COMMANDS).as_object();

        let data = obj.get_slot(graphics_path_slots::DATA).as_object();

        let fill_rule = obj
            .get_slot(graphics_path_slots::_WINDING)
            .coerce_to_string(activation)?
            .parse()
            .expect("AS3 setter guarantees value of winding");

        if let (Some(commands), Some(data)) = (commands, data) {
            process_commands(
                activation,
                drawing,
                &commands.as_vector_storage().unwrap(),
                &data.as_vector_storage().unwrap(),
                fill_rule,
            )?;
        }
    } else if class == activation.avm2().class_defs().graphicssolidfill {
        let fill_color = handle_solid_fill(activation, obj)?;
        // FP treats a color of u32::MAX as no fill here.
        if fill_color.color == u32::MAX {
            drawing.set_fill_style(None);
        } else {
            drawing.set_fill_style(Some(fill_color.to_style()));
        }
    } else if class == activation.avm2().class_defs().graphicsshaderfill {
        tracing::warn!("Graphics shader fill unimplemented {:?}", class);
        drawing.set_fill_style(None);
    } else if class == activation.avm2().class_defs().graphicsstroke {
        let thickness = obj
            .get_slot(graphics_stroke_slots::THICKNESS)
            .coerce_to_number(activation)?;

        if thickness.is_nan() {
            drawing.set_line_style(None);
        } else {
            let caps = {
                let caps = obj
                    .get_slot(graphics_stroke_slots::_CAPS)
                    .coerce_to_string(activation);
                caps_to_cap_style(caps.ok())
            };
            let fill = {
                let fill = obj.get_slot(graphics_stroke_slots::FILL).as_object();

                if let Some(fill) = fill {
                    handle_stroke_igraphics_fill(activation, drawing, &fill)?
                } else {
                    None
                }
            };

            let joints = obj
                .get_slot(graphics_stroke_slots::_JOINTS)
                .coerce_to_string(activation)
                .ok();
            let miter_limit = obj
                .get_slot(graphics_stroke_slots::MITER_LIMIT)
                .coerce_to_number(activation)?;
            let pixel_hinting = obj
                .get_slot(graphics_stroke_slots::PIXEL_HINTING)
                .coerce_to_boolean();
            let scale_mode = obj
                .get_slot(graphics_stroke_slots::_SCALE_MODE)
                .coerce_to_string(activation)?;

            let width = Twips::from_pixels(thickness.clamp(0.0, 255.0));
            let join_style = joints_to_join_style(joints, miter_limit);
            let (allow_scale_x, allow_scale_y) = scale_mode_to_allow_scale_bits(&scale_mode)?;

            let mut line_style = LineStyle::new()
                .with_width(width)
                .with_start_cap(caps)
                .with_end_cap(caps)
                .with_join_style(join_style)
                .with_allow_scale_x(allow_scale_x)
                .with_allow_scale_y(allow_scale_y)
                .with_is_pixel_hinted(pixel_hinting)
                .with_allow_close(false);

            if let Some(fill) = fill {
                line_style = line_style.with_fill_style(fill);
            }

            drawing.set_line_style(Some(line_style));
        }
    } else if class == activation.avm2().class_defs().graphicstrianglepath {
        handle_graphics_triangle_path(activation, drawing, obj)?;
    } else {
        panic!("Unknown graphics data class {class:?}");
    }

    Ok(())
}

fn handle_graphics_triangle_path<'gc>(
    activation: &mut Activation<'_, 'gc>,
    drawing: &mut Drawing,
    obj: &Object<'gc>,
) -> Result<(), Error<'gc>> {
    let culling = {
        let culling = obj
            .get_slot(graphics_triangle_path_slots::_CULLING)
            .coerce_to_string(activation)?;

        TriangleCulling::from_avm2_str(&culling)
            .ok_or_else(|| make_error_2008(activation, "culling"))?
    };

    let vertices = obj
        .get_slot(graphics_triangle_path_slots::VERTICES)
        .as_object();
    let indices = obj
        .get_slot(graphics_triangle_path_slots::INDICES)
        .as_object();
    let uvt_data = obj
        .get_slot(graphics_triangle_path_slots::UVT_DATA)
        .as_object();

    if let Some(vertices) = vertices {
        // FIXME Triangles should be drawn using non-zero winding rule.
        avm2_stub_method!(
            activation,
            "flash.display.Graphics",
            "drawGraphicsData",
            "GraphicsTrianglePath winding behavior"
        );

        if uvt_data.is_some() {
            avm2_stub_method!(
                activation,
                "flash.display.Graphics",
                "drawGraphicsData",
                "GraphicsTrianglePath with uvt data"
            );
        }

        draw_triangles_internal(
            activation,
            drawing,
            &vertices,
            indices.as_ref(),
            uvt_data.as_ref(),
            culling,
        )?;
    }

    Ok(())
}

fn handle_stroke_igraphics_fill<'gc>(
    activation: &mut Activation<'_, 'gc>,
    drawing: &mut Drawing,
    obj: &Object<'gc>,
) -> Result<Option<FillStyle>, Error<'gc>> {
    let class = obj.instance_class();

    if class == activation.avm2().class_defs().graphicsbitmapfill {
        let style = handle_bitmap_fill(activation, drawing, obj)?;
        Ok(Some(style))
    } else if class == activation.avm2().class_defs().graphicsendfill {
        Ok(None)
    } else if class == activation.avm2().class_defs().graphicsgradientfill {
        let style = handle_gradient_fill(activation, obj)?;
        Ok(Some(style))
    } else if class == activation.avm2().class_defs().graphicssolidfill {
        let fill_color = handle_solid_fill(activation, obj)?;
        // Unlike as a top-level graphics data object, a GraphicsSolidFill in a
        // GraphicsStroke's fill does not have special handling for a color of u32::MAX.
        Ok(Some(fill_color.to_style()))
    } else if class == activation.avm2().class_defs().graphicsshaderfill {
        tracing::warn!("Graphics shader fill unimplemented {:?}", class);
        Ok(None)
    } else {
        tracing::warn!("Unknown graphics fill class {:?}", class);
        Ok(None)
    }
}

fn handle_solid_fill<'gc>(
    activation: &mut Activation<'_, 'gc>,
    obj: &Object<'gc>,
) -> Result<FillColor, Error<'gc>> {
    let alpha = obj
        .get_slot(graphics_solid_fill_slots::ALPHA)
        .coerce_to_number(activation)
        .unwrap_or(1.0);

    let color = obj
        .get_slot(graphics_solid_fill_slots::COLOR)
        .coerce_to_u32(activation)
        .unwrap_or(0);

    Ok(FillColor { color, alpha })
}

fn handle_gradient_fill<'gc>(
    activation: &mut Activation<'_, 'gc>,
    obj: &Object<'gc>,
) -> Result<FillStyle, Error<'gc>> {
    let alphas = obj
        .get_slot(graphics_gradient_fill_slots::ALPHAS)
        .as_object();
    let ratios = obj
        .get_slot(graphics_gradient_fill_slots::RATIOS)
        .as_object();

    let colors = obj
        .get_slot(graphics_gradient_fill_slots::COLORS)
        .as_object()
        .ok_or_else(|| make_error_2007(activation, "colors"))?;

    let gradient_type = {
        let gradient_type = obj
            .get_slot(graphics_gradient_fill_slots::_TYPE)
            .coerce_to_string(activation)?;

        parse_gradient_type(activation, gradient_type)?
    };

    let records = build_gradient_records(
        activation,
        &colors.as_array_storage().expect("Guaranteed by AS"),
        alphas,
        ratios,
    )?;

    let matrix = {
        let matrix = obj
            .get_slot(graphics_gradient_fill_slots::MATRIX)
            .as_object();

        match matrix {
            Some(matrix) => Matrix::from(object_to_matrix(matrix)),
            None => Matrix::IDENTITY,
        }
    };

    let spread = {
        let spread_method = obj
            .get_slot(graphics_gradient_fill_slots::_SPREAD_METHOD)
            .coerce_to_string(activation)?;

        parse_spread_method(spread_method)
    };

    let interpolation = {
        let interpolation_method = obj
            .get_slot(graphics_gradient_fill_slots::_INTERPOLATION_METHOD)
            .coerce_to_string(activation)?;

        parse_interpolation_method(interpolation_method)
    };

    let focal_point = obj
        .get_slot(graphics_gradient_fill_slots::FOCAL_POINT_RATIO)
        .coerce_to_number(activation)?;

    let fill = match gradient_type {
        GradientType::Linear => FillStyle::LinearGradient(Gradient {
            matrix,
            spread,
            interpolation,
            records,
        }),
        GradientType::Radial if focal_point == 0.0 => FillStyle::RadialGradient(Gradient {
            matrix,
            spread,
            interpolation,
            records,
        }),
        _ => FillStyle::FocalGradient {
            gradient: Gradient {
                matrix,
                spread,
                interpolation,
                records,
            },
            focal_point: Fixed8::from_f64(focal_point),
        },
    };

    Ok(fill)
}

fn handle_bitmap_fill<'gc>(
    activation: &mut Activation<'_, 'gc>,
    drawing: &mut Drawing,
    obj: &Object<'gc>,
) -> Result<FillStyle, Error<'gc>> {
    let bitmap_data = obj
        .get_slot(graphics_bitmap_fill_slots::BITMAP_DATA)
        .as_object()
        .ok_or_else(|| make_error_2007(activation, "bitmap"))?
        .as_bitmap_data()
        .expect("Bitmap argument is ensured to be a BitmapData from actionscript");

    let matrix = obj
        .get_slot(graphics_bitmap_fill_slots::MATRIX)
        .as_object()
        .map(|matrix| Matrix::from(object_to_matrix(matrix)))
        .unwrap_or(Matrix::IDENTITY);

    let is_repeating = obj
        .get_slot(graphics_bitmap_fill_slots::REPEAT)
        .coerce_to_boolean();

    let is_smoothed = obj
        .get_slot(graphics_bitmap_fill_slots::SMOOTH)
        .coerce_to_boolean();

    let handle = bitmap_data.bitmap_handle(activation.gc(), activation.context.renderer);

    let bitmap = ruffle_render::bitmap::BitmapInfo {
        handle,
        width: bitmap_data.width(),
        height: bitmap_data.height(),
    };

    let scale_matrix = Matrix::scale(
        (Twips::TWIPS_PER_PIXEL as i16).into(),
        (Twips::TWIPS_PER_PIXEL as i16).into(),
    );

    let id = drawing.add_bitmap(bitmap);

    let style = FillStyle::Bitmap {
        id,
        matrix: matrix * scale_matrix,
        is_smoothed,
        is_repeating,
    };

    Ok(style)
}
