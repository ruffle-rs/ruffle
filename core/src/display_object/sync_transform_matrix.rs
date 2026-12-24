//! Synchronization/computation between matrix and transform (i.e. scale/rotation/skew).

use crate::fixed16_math::Fixed16Ext;
use ruffle_render::matrix::Matrix;
use swf::Fixed16;

use crate::types::{Degrees, Percent};

pub(crate) fn props_from_matrix(matrix: Matrix) -> (Degrees, Percent, Percent, f64) {
    let atan2 = |x: f64, y: f64| {
        let nan_to_neginf = |x: f64| if x.is_nan() { f64::NEG_INFINITY } else { x };

        let x = nan_to_neginf(x);
        let y = nan_to_neginf(y);
        if (x, y) == (0.0, 0.0) {
            // different value from Number.atan2 or Math.atan2.
            return std::f64::consts::PI / 2.0;
        }
        f64::atan2(x, y)
    };

    let nan_to_zero = |x: f64| {
        if x.is_nan() { 0.0 } else { x }
    };

    let Matrix { a, b, c, d, .. } = matrix;
    let a = f64::from(a);
    let b = f64::from(b);
    let c = f64::from(c);
    let d = f64::from(d);

    // If this object's transform matrix is:
    // [[a c tx]
    //  [b d ty]]
    // After transformation, the X-axis and Y-axis will turn into the column vectors x' = <a, b> and y' = <c, d>.
    // We derive the scale, rotation, and skew values from these transformed axes.
    // The skew value is not exposed by ActionScript, but is remembered internally.
    // xscale = len(x')
    // yscale = len(y')
    // rotation = atan2(b, a)  (the rotation of x' from the normal x-axis).
    // skew = atan2(-c, d) - atan2(b, a)  (the signed difference between y' and x' rotation)

    // This can produce some surprising results due to the overlap between flipping/rotation/skewing.
    // For example, in Flash, using Modify->Transform->Flip Horizontal and then tracing _xscale, _yscale, and _rotation
    // will output 100, 100, and 180. (a horizontal flip could also be a 180 degree skew followed by 180 degree rotation!)
    let xsignum = if a == -1.0 && b == 0.0 && c == 0.0 && d == 1.0 {
        -1.0
    } else {
        1.0
    };
    let ysignum = if (a * d) < (b * c) { -1.0 } else { 1.0 };

    let scale_x = xsignum * f64::sqrt(a * a + b * b);
    let scale_y = xsignum * ysignum * f64::sqrt(c * c + d * d);

    let rotation = if (nan_to_zero(a), b, c) == (0.0, 0.0, 0.0) && d > 0.0 {
        0.0
    } else {
        // `xsignum` multiplication is required here for pi difference.
        f64::atan2(xsignum * b, xsignum * a)
    };
    let skew = {
        let rotation_y = if (b, c, nan_to_zero(d)) == (0.0, 0.0, 0.0) && a > 0.0 {
            0.0
        } else {
            // `ysignum` multiplication is required here for pi difference.
            atan2(-ysignum * c, ysignum * d)
        };
        let rotation_x = if (nan_to_zero(a), b, c) == (0.0, 0.0, 0.0) && d > 0.0 {
            0.0
        } else {
            atan2(b, a)
        };
        rotation_y - rotation_x
    };

    let scale_x = Percent::from_unit(scale_x);
    let scale_y = Percent::from_unit(scale_y);
    let rotation = Degrees::from_radians(rotation);

    (rotation, scale_x, scale_y, skew)
}

pub(crate) fn matrix_from_props(
    degrees: Degrees,
    scale_x: Percent,
    scale_y: Percent,
    skew: f64,
) -> Matrix {
    let rotation = Fixed16::from_f64_or_min(degrees.into());
    let skew = Fixed16::from_f64_or_min(skew.to_degrees());
    let scale_x = Fixed16::from_f64_or_min(scale_x.unit());
    let scale_y = Fixed16::from_f64_or_min(scale_y.unit());

    let (sin_x, cos_x) = rotation.sin_cos_degrees();
    // Wraps like FP; visible past +-32768 deg.
    let (sin_y, cos_y) = rotation.wrapping_add(skew).sin_cos_degrees();

    Matrix {
        // Only MIN * -1 can overflow here; it wraps back to MIN.
        a: cos_x.rounding_mul(scale_x).to_f32(),
        b: sin_x.rounding_mul(scale_x).to_f32(),
        // Negate in 16.16 so -32768 stays -32768, as in FP.
        c: sin_y.rounding_mul(scale_y).wrapping_neg().to_f32(),
        d: cos_y.rounding_mul(scale_y).to_f32(),
        ..Default::default()
    }
}

/// from_swf_matrix includes tweaks specific to SWF PlaceObject family tags.
pub(crate) fn from_swf_matrix(swf_matrix: swf::Matrix) -> (Degrees, Percent, Percent, f64, Matrix) {
    let matrix: Matrix = swf_matrix.into();
    let (mut rotation, mut scale_x, mut scale_y, mut skew) = props_from_matrix(matrix);

    let negate_scale_x = matrix.a < 0.0 && (matrix.b, matrix.c) == (0.0, 0.0) && matrix.d > 0.0;
    let negate_scale_y = !negate_scale_x && matrix.a * matrix.d < matrix.b * matrix.c;

    if negate_scale_x {
        scale_x = Percent::from(-scale_x.percent());
        rotation = Degrees::from_radians(std::f64::consts::PI);
    }

    // invariant: matrix.
    // - `scale_y *= -1` reverses the sign of `c` and `d`.
    // - `skew += pi` also reverses the sign of `c` and `d`.
    if negate_scale_y {
        scale_y = Percent::from(-scale_y.percent());
        skew = (skew + std::f64::consts::PI).rem_euclid(2.0 * std::f64::consts::PI);
    }

    // atan2(0, 0) is generally arbitrary.
    if (matrix.a, matrix.b) == (0.0, 0.0) {
        rotation = Degrees::from_radians(std::f64::consts::PI / 2.0);
    }

    // TODO: Refactoring
    // I think it's possible to simplify/merge those logics to props_from_matrix.
    if (matrix.b, matrix.c, matrix.d) == (0.0, 0.0, 0.0) && matrix.a > 0.0 {
        skew = (std::f32::consts::PI / 2.0 - f32::atan2(matrix.b, matrix.a)) as f64;
    }
    if (matrix.a, matrix.b, matrix.c) == (0.0, 0.0, 0.0) && matrix.d > 0.0 {
        skew = (f32::atan2(-matrix.c, matrix.d) - std::f32::consts::PI / 2.0) as f64;
    }

    (rotation, scale_x, scale_y, skew, matrix)
}

pub(crate) fn to_skip_update(value: f64, matrix: &Matrix) -> bool {
    // FIXME - this isn't quite correct. In Flash player,
    // trying to set rotation to NaN does nothing if the current
    // matrix 'b' and 'd' terms are both zero. However, if one
    // of those terms is non-zero, then the entire matrix gets
    // modified in a way that depends on its starting values.
    // I haven't been able to figure out how to reproduce those
    // values, so for now, we never modify the matrix if the
    // rotation is NaN. Hopefully, there are no SWFs depending
    // on the weird behavior when b or d is non-zero.
    value.is_nan() && matrix.a == 0.0 && matrix.b == 0.0 && matrix.c == 0.0 && matrix.d >= 0.0
}
