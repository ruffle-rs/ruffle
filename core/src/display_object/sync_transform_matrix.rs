// Synchronization/computation between matrix and transform (i.e. scale/rotation/skew).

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
        (rotation_y - rotation_x).rem_euclid(2.0 * std::f64::consts::PI)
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
    fn to_fixed16(value: f64) -> Fixed16 {
        // Out of range is MIN even if positive; from_f64 truncates and maps NaN to 0.
        if value.abs() >= 32768.0 {
            Fixed16::MIN
        } else {
            Fixed16::from_f64(value)
        }
    }

    fn fixed16_mul_round(a: Fixed16, b: Fixed16) -> Fixed16 {
        // FP rounds 16.16 products to nearest, with ties upward.
        let half = 1 << (Fixed16::FRACTIONAL_BITS - 1);
        let product = (i64::from(a.get()) * i64::from(b.get()) + half) >> Fixed16::FRACTIONAL_BITS;
        // Only MIN * -1 can overflow; it wraps back to MIN.
        Fixed16::from_bits(product as i32)
    }

    fn fixed16_sin_cos(degrees: Fixed16) -> (Fixed16, Fixed16) {
        // TODO: FP takes the sine from its own table; rounding the f64 sine only matches it
        // at some angles (30 does, 30.1 doesn't).
        let (sin, cos) = degrees.to_f64().to_radians().sin_cos();
        let round = |value: f64| Fixed16::from_bits((value * 65536.0).round() as i32);
        (round(sin), round(cos))
    }

    let rotation = to_fixed16(degrees.into());
    let skew = to_fixed16(skew.to_degrees());
    let scale_x = to_fixed16(scale_x.unit());
    let scale_y = to_fixed16(scale_y.unit());
    let (sin_x, cos_x) = fixed16_sin_cos(rotation);
    let (sin_y, cos_y) = fixed16_sin_cos(rotation.wrapping_add(skew));

    Matrix {
        a: fixed16_mul_round(cos_x, scale_x).to_f32(),
        b: fixed16_mul_round(sin_x, scale_x).to_f32(),
        // Negate in 16.16 so -32768 stays -32768, as in FP.
        c: fixed16_mul_round(sin_y, scale_y).wrapping_neg().to_f32(),
        d: fixed16_mul_round(cos_y, scale_y).to_f32(),
        ..Default::default()
    }
}

/// from_swf_matrix includes tweaks specific to SWF PlaceObject family tags.
pub(crate) fn from_swf_matrix(swf_matrix: swf::Matrix) -> (Degrees, Percent, Percent, f64, Matrix) {
    let matrix: Matrix = swf_matrix.into();
    let (mut rotation, mut scale_x, mut scale_y, mut skew) = props_from_matrix(matrix);

    let negate_scale_x = swf_matrix.a < Fixed16::ZERO
        && (swf_matrix.b, swf_matrix.c) == (Fixed16::ZERO, Fixed16::ZERO)
        && swf_matrix.d > Fixed16::ZERO;
    let negate_scale_y =
        !negate_scale_x && swf_matrix.a * swf_matrix.d < swf_matrix.b * swf_matrix.c;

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
    if (swf_matrix.a, swf_matrix.b) == (Fixed16::ZERO, Fixed16::ZERO) {
        rotation = Degrees::from_radians(std::f64::consts::PI / 2.0);
    }

    // TODO: Refactoring
    // I think it's possible to simplify/merge those logics to props_from_matrix.
    if (swf_matrix.b, swf_matrix.c, swf_matrix.d) == (Fixed16::ZERO, Fixed16::ZERO, Fixed16::ZERO)
        && swf_matrix.a > Fixed16::ZERO
    {
        skew = std::f64::consts::PI / 2.0 - f64::atan2(swf_matrix.b.into(), swf_matrix.a.into());
    }
    if (swf_matrix.a, swf_matrix.b, swf_matrix.c) == (Fixed16::ZERO, Fixed16::ZERO, Fixed16::ZERO)
        && swf_matrix.d > Fixed16::ZERO
    {
        skew = f64::atan2((-swf_matrix.c).into(), swf_matrix.d.into()) - std::f64::consts::PI / 2.0;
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
